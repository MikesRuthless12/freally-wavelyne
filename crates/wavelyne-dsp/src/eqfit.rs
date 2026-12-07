//! ⛔⛔ **`Wavelyne EQ`'s pure helpers** — what its face calls off the audio thread (TASK-621):
//! sketching bands from a drawn curve, matching one spectrum to another, grabbing a peak, the
//! collision marks between two instances' spectra, and the piano display's notes.
//!
//! ## ⛔ D2 — sketch and match are full parametric bands
//!
//! the M12–M14 patents check (its design-arounds in the roadmap's TASK-620; the write-up is in `freally-private-docs`), D2: a curve is fitted with **ordinary
//! parametric bands** — each band's type, frequency, gain and Q found by peak-picking the
//! residual, then refined together by nonlinear least squares over those parameters, and realised
//! as the EQ's own biquad sections. ⛔ Never a target written as a weighted sum of fixed basis
//! functions with their weights solved by least squares, pseudo-inverse or any matching criterion.
//! Match is the same fit, run on the smoothed difference between two spectra.
//!
//! ## ⛔ D1 — collisions are two level curves compared, nothing more
//!
//! The other instances' spectra are shown as they are (each its own analyser's, smoothed and
//! averaged), and a collision is marked where **both** stand above the display floor and within a
//! set number of decibels of each other — a comparison of raw magnitudes per frequency region.
//! ⛔ Never loudness, specific or partial loudness, excitation or a masking threshold of one signal
//! in the presence of another; never a loudness loss; never masking events ranked or selected;
//! never a band moved from a comparison. The producer moves the bands. Pinned by
//! `a_collision_is_two_levels_close_together_and_nothing_else`.

use crate::eqdesign::{self, BandShape, Discretise, Shape};

/// How close a sketch must come to the drawn curve everywhere, dB.
pub const SKETCH_TOLERANCE_DB: f64 = 0.5;

/// The most bands a fit proposes: the EQ's.
pub const MOST_BANDS: usize = 24;

/// ⛔ **A band a fit proposes** — every one an ordinary band of the EQ at 12 dB/oct.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FittedBand {
    /// Bell, low or high shelf, low or high cut.
    pub shape: Shape,
    /// Its frequency, Hz.
    pub freq_hz: f64,
    /// Its gain, dB (none on a cut).
    pub gain_db: f64,
    /// Its Q.
    pub q: f64,
}

impl FittedBand {
    fn band_shape(&self) -> BandShape {
        BandShape {
            shape: self.shape,
            freq_hz: self.freq_hz,
            gain_db: self.gain_db,
            q: self.q,
            slope: 12.0,
            brickwall: false,
        }
    }
}

/// The bands' curve, dB, at each of `hz`, at `rate` (the EQ's zero-latency sections).
#[must_use]
pub fn bands_db(bands: &[FittedBand], hz: &[f64], rate: f64) -> Vec<f64> {
    let mut out = vec![0.0; hz.len()];
    for band in bands {
        add_band(band, hz, rate, &mut out, 1.0);
    }
    out
}

fn add_band(band: &FittedBand, hz: &[f64], rate: f64, out: &mut [f64], sign: f64) {
    let sections = eqdesign::design(&band.band_shape(), Discretise::Classic, rate);
    for (slot, freq) in out.iter_mut().zip(hz) {
        *slot += sign * sections.db_at(*freq, rate);
    }
}

/// The parameters of one band the refinement moves: log2 of its frequency, its gain, log2 of
/// its Q.
fn to_params(band: &FittedBand) -> [f64; 3] {
    [
        band.freq_hz.max(1.0).log2(),
        band.gain_db,
        band.q.max(0.01).log2(),
    ]
}

fn from_params(shape: Shape, p: [f64; 3]) -> FittedBand {
    FittedBand {
        shape,
        freq_hz: p[0].exp2().clamp(20.0, 20_000.0),
        gain_db: if shape.has_gain() {
            p[1].clamp(-24.0, 24.0)
        } else {
            0.0
        },
        q: p[2].exp2().clamp(0.1, 18.0),
    }
}

/// The largest error of `bands` against `target`, dB.
fn worst(bands: &[FittedBand], hz: &[f64], target: &[f64], rate: f64) -> f64 {
    bands_db(bands, hz, rate)
        .iter()
        .zip(target)
        .fold(0.0_f64, |most, (got, want)| most.max((got - want).abs()))
}

/// ⛔ **Nonlinear least squares over every band's frequency, gain and Q** (Levenberg–Marquardt,
/// a numeric Jacobian, the normal equations solved directly). D2's refinement: the parameters are
/// the bands' own.
fn refine(bands: &mut [FittedBand], hz: &[f64], target: &[f64], rate: f64, rounds: usize) {
    let unknowns = bands.len() * 3;
    if unknowns == 0 {
        return;
    }
    let points = hz.len();
    let residual = |bands: &[FittedBand]| -> Vec<f64> {
        bands_db(bands, hz, rate)
            .iter()
            .zip(target)
            .map(|(got, want)| want - got)
            .collect()
    };
    let cost = |r: &[f64]| r.iter().map(|e| e * e).sum::<f64>();
    let mut r = residual(bands);
    let mut lambda = 1e-2;
    for _ in 0..rounds {
        // The Jacobian of the model, column by column: each parameter moves only its own band.
        let mut jacobian = vec![0.0; points * unknowns];
        for (b, band) in bands.iter().enumerate() {
            let base = to_params(band);
            let mut own = vec![0.0; points];
            add_band(band, hz, rate, &mut own, 1.0);
            for k in 0..3 {
                if k == 1 && !band.shape.has_gain() {
                    continue;
                }
                let step = if k == 1 { 0.01 } else { 1e-4 };
                let mut moved = base;
                moved[k] += step;
                let mut nudged = vec![0.0; points];
                add_band(&from_params(band.shape, moved), hz, rate, &mut nudged, 1.0);
                for i in 0..points {
                    jacobian[i * unknowns + b * 3 + k] = (nudged[i] - own[i]) / step;
                }
            }
        }
        // (JᵀJ + λ·diag) Δ = Jᵀ r
        let mut normal = vec![0.0; unknowns * unknowns];
        let mut gradient = vec![0.0; unknowns];
        for i in 0..points {
            let row = &jacobian[i * unknowns..(i + 1) * unknowns];
            for a in 0..unknowns {
                if row[a] == 0.0 {
                    continue;
                }
                gradient[a] += row[a] * r[i];
                for b in 0..unknowns {
                    normal[a * unknowns + b] += row[a] * row[b];
                }
            }
        }
        let before = cost(&r);
        let mut improved = false;
        for _ in 0..8 {
            let mut system = normal.clone();
            for a in 0..unknowns {
                let d = system[a * unknowns + a];
                system[a * unknowns + a] = d + lambda * d.max(1e-9);
            }
            let Some(delta) = solve(&mut system, &mut gradient.clone(), unknowns) else {
                lambda *= 10.0;
                continue;
            };
            let trial: Vec<FittedBand> = bands
                .iter()
                .enumerate()
                .map(|(b, band)| {
                    let mut p = to_params(band);
                    for k in 0..3 {
                        p[k] += delta[b * 3 + k];
                    }
                    from_params(band.shape, p)
                })
                .collect();
            let trial_r = residual(&trial);
            if cost(&trial_r) < before {
                bands.copy_from_slice(&trial);
                r = trial_r;
                lambda = (lambda * 0.3).max(1e-9);
                improved = true;
                break;
            }
            lambda *= 10.0;
        }
        if !improved || before - cost(&r) < 1e-10 * before.max(1e-12) {
            break;
        }
    }
}

/// Gaussian elimination with partial pivoting; `None` if singular.
fn solve(matrix: &mut [f64], rhs: &mut [f64], n: usize) -> Option<Vec<f64>> {
    for col in 0..n {
        let pivot = (col..n).max_by(|a, b| {
            matrix[a * n + col]
                .abs()
                .total_cmp(&matrix[b * n + col].abs())
        })?;
        if matrix[pivot * n + col].abs() < 1e-300 {
            return None;
        }
        if pivot != col {
            for k in 0..n {
                matrix.swap(col * n + k, pivot * n + k);
            }
            rhs.swap(col, pivot);
        }
        for row in col + 1..n {
            let factor = matrix[row * n + col] / matrix[col * n + col];
            if factor == 0.0 {
                continue;
            }
            for k in col..n {
                matrix[row * n + k] -= factor * matrix[col * n + k];
            }
            rhs[row] -= factor * rhs[col];
        }
    }
    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let mut sum = rhs[row];
        for k in row + 1..n {
            sum -= matrix[row * n + k] * x[k];
        }
        x[row] = sum / matrix[row * n + row];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// ⛔ **The next band the residual asks for**, by peak-picking: its largest error. At an edge of
/// the drawing that keeps going — a shelf (or, past −12 dB and falling, a cut); anywhere else a
/// bell of that gain whose width is where the error falls to half.
fn pick(hz: &[f64], residual: &[f64]) -> FittedBand {
    let n = hz.len();
    let (peak, value) = residual
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .unwrap_or((0, 0.0));
    let half = value * 0.5;
    let mut low = peak;
    while low > 0 && (residual[low] - half) * value.signum() > 0.0 {
        low -= 1;
    }
    let mut high = peak;
    while high + 1 < n && (residual[high] - half) * value.signum() > 0.0 {
        high += 1;
    }
    let at_low_edge = low == 0 && (residual[0] - half) * value.signum() > 0.0;
    let at_high_edge = high + 1 == n && (residual[n - 1] - half) * value.signum() > 0.0;
    if at_low_edge && !at_high_edge {
        let corner = hz[high.min(n - 1)];
        if value < -12.0 {
            return FittedBand {
                shape: Shape::LowCut,
                freq_hz: corner,
                gain_db: 0.0,
                q: core::f64::consts::FRAC_1_SQRT_2,
            };
        }
        return FittedBand {
            shape: Shape::LowShelf,
            freq_hz: corner,
            gain_db: value,
            q: core::f64::consts::FRAC_1_SQRT_2,
        };
    }
    if at_high_edge && !at_low_edge {
        let corner = hz[low];
        if value < -12.0 {
            return FittedBand {
                shape: Shape::HighCut,
                freq_hz: corner,
                gain_db: 0.0,
                q: core::f64::consts::FRAC_1_SQRT_2,
            };
        }
        return FittedBand {
            shape: Shape::HighShelf,
            freq_hz: corner,
            gain_db: value,
            q: core::f64::consts::FRAC_1_SQRT_2,
        };
    }
    let octaves = (hz[high] / hz[low].max(1e-9)).log2().max(0.05);
    let ratio = octaves.exp2();
    let q = (ratio.sqrt() / (ratio - 1.0)).clamp(0.1, 18.0);
    FittedBand {
        shape: Shape::Bell,
        freq_hz: hz[peak],
        gain_db: value.clamp(-24.0, 24.0),
        q,
    }
}

/// ⛔⛔ **Sketch: the fewest bands that follow a drawn curve within half a decibel** (D2).
///
/// `curve` is the drawing, `(Hz, dB)`, rising in frequency (a point every few hundredths of an
/// octave is plenty). Bands are added one at a time where the error is largest and all refined
/// together; then each is tried without, and left out where the rest still hold the curve. At most
/// `most` bands (24 at most). Answers the bands, worst error last reached aside.
#[must_use]
pub fn sketch(curve: &[(f64, f64)], sample_rate: f64, most: usize) -> Vec<FittedBand> {
    let hz: Vec<f64> = curve.iter().map(|(f, _)| *f).collect();
    let target: Vec<f64> = curve.iter().map(|(_, db)| *db).collect();
    fit(
        &hz,
        &target,
        sample_rate,
        most.min(MOST_BANDS),
        SKETCH_TOLERANCE_DB,
    )
}

fn fit(hz: &[f64], target: &[f64], rate: f64, most: usize, tolerance: f64) -> Vec<FittedBand> {
    if hz.is_empty() {
        return Vec::new();
    }
    let mut bands: Vec<FittedBand> = Vec::new();
    while bands.len() < most {
        let model = bands_db(&bands, hz, rate);
        let residual: Vec<f64> = target.iter().zip(&model).map(|(t, m)| t - m).collect();
        if residual.iter().all(|e| e.abs() <= tolerance) {
            break;
        }
        bands.push(pick(hz, &residual));
        refine(&mut bands, hz, target, rate, 40);
    }
    // ⛔ The fewest: each band tried without, the rest refined, and left out where they hold.
    let mut index = 0;
    while index < bands.len() && bands.len() > 1 {
        let mut fewer = bands.clone();
        fewer.remove(index);
        refine(&mut fewer, hz, target, rate, 40);
        if worst(&fewer, hz, target, rate) <= tolerance {
            bands = fewer;
        } else {
            index += 1;
        }
    }
    // Bells at nothing are no band.
    bands.retain(|band| !band.shape.has_gain() || band.gain_db.abs() > 0.01);
    bands
}

/// ⛔⛔ **Match: the correction from this spectrum to a reference** — each `(Hz, dB)`, the same
/// frequencies — as a curve: the difference, smoothed by `octaves` (a sixth to a third is usual),
/// held to ±`most_db`.
#[must_use]
pub fn match_curve(
    reference: &[(f64, f64)],
    this: &[(f64, f64)],
    octaves: f64,
    most_db: f64,
) -> Vec<(f64, f64)> {
    let difference: Vec<f64> = reference
        .iter()
        .zip(this)
        .map(|((_, want), (_, have))| want - have)
        .collect();
    let mut smoothed = vec![0.0; difference.len()];
    crate::fft::smooth_octaves(
        &difference,
        &mut smoothed,
        |index| reference.get(index).map_or(0.0, |(hz, _)| *hz),
        octaves,
        octaves,
    );
    reference
        .iter()
        .zip(smoothed)
        .map(|((hz, _), db)| (*hz, db.clamp(-most_db, most_db)))
        .collect()
}

/// ⛔ **Match as bands**: [`match_curve`] fitted as [`sketch`] fits, with `detail` (0–1) setting
/// how many bands it may use (1 at none, 24 at all) and how close it comes (1 dB to 0.5 dB).
#[must_use]
pub fn match_bands(
    reference: &[(f64, f64)],
    this: &[(f64, f64)],
    detail: f64,
    sample_rate: f64,
) -> Vec<FittedBand> {
    let detail = detail.clamp(0.0, 1.0);
    let octaves = 0.5f64.mul_add(-detail, 2.0 / 3.0);
    let curve = match_curve(reference, this, octaves, 24.0);
    let hz: Vec<f64> = curve.iter().map(|(f, _)| *f).collect();
    let target: Vec<f64> = curve.iter().map(|(_, db)| *db).collect();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let most = (1.0 + detail * 23.0).round() as usize;
    fit(&hz, &target, sample_rate, most, 1.0 - 0.5 * detail)
}

/// ⛔ **A peak grabbed off a spectrum.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grabbed {
    /// Where its top is, Hz.
    pub freq_hz: f64,
    /// How far it stands above its surroundings, dB.
    pub prominence_db: f64,
    /// A Q as wide as its top 3 dB.
    pub q: f64,
}

/// ⛔ **Grab: the peak nearest the pointer** — the highest point of `spectrum` (`(Hz, dB)`, rising)
/// within `reach` octaves of `at_hz`, how far it stands over the lower of its two sides, and a Q
/// as wide as its top 3 dB. A band is put there with that Q; its gain is the producer's drag.
#[must_use]
pub fn grab(spectrum: &[(f64, f64)], at_hz: f64, reach: f64) -> Option<Grabbed> {
    let near: Vec<usize> = spectrum
        .iter()
        .enumerate()
        .filter(|(_, (hz, _))| (hz / at_hz.max(1e-9)).log2().abs() <= reach)
        .map(|(index, _)| index)
        .collect();
    let peak = *near
        .iter()
        .max_by(|a, b| spectrum[**a].1.total_cmp(&spectrum[**b].1))?;
    let (freq_hz, top) = spectrum[peak];
    let edge = |step: isize| -> (usize, f64) {
        let mut at = peak;
        let mut lowest = top;
        while let Some(next) = at.checked_add_signed(step).filter(|n| *n < spectrum.len()) {
            if (spectrum[next].0 / freq_hz).log2().abs() > 2.0 * reach.max(0.1) {
                break;
            }
            if spectrum[next].1 > spectrum[at].1 + 0.5 {
                break;
            }
            at = next;
            lowest = lowest.min(spectrum[at].1);
        }
        (at, lowest)
    };
    let (_, left_floor) = edge(-1);
    let (_, right_floor) = edge(1);
    let prominence_db = top - left_floor.max(right_floor);
    let mut low = peak;
    while low > 0 && spectrum[low].1 > top - 3.0 {
        low -= 1;
    }
    let mut high = peak;
    while high + 1 < spectrum.len() && spectrum[high].1 > top - 3.0 {
        high += 1;
    }
    let octaves = (spectrum[high].0 / spectrum[low].0.max(1e-9))
        .log2()
        .max(0.02);
    let ratio = octaves.exp2();
    Some(Grabbed {
        freq_hz,
        prominence_db,
        q: (ratio.sqrt() / (ratio - 1.0)).clamp(0.1, 18.0),
    })
}

/// ⛔ **Resonances on a long-term spectrum, as bells to cut them** — the assisted de-resonating
/// (rule-based, nothing trained): every peak of `spectrum` (`(Hz, dB)`, rising) standing at least
/// `prominence_db` over its surroundings becomes a bell at its frequency and width, cutting it by
/// `amount` (0–1) of how far it stands out, the most prominent first, at most `most`.
#[must_use]
pub fn find_resonances(
    spectrum: &[(f64, f64)],
    prominence_db: f64,
    amount: f64,
    most: usize,
) -> Vec<FittedBand> {
    let mut found: Vec<(f64, FittedBand)> = Vec::new();
    for index in 1..spectrum.len().saturating_sub(1) {
        let (hz, db) = spectrum[index];
        if db < spectrum[index - 1].1 || db < spectrum[index + 1].1 {
            continue;
        }
        // ⚠ Reaching half an octave either way, so its sides are walked far enough to find its
        // floor — and a lesser peak beside a greater one is the greater one's, not its own.
        let Some(peak) = grab(spectrum, hz, 0.5) else {
            continue;
        };
        if (peak.freq_hz - hz).abs() > f64::EPSILON || peak.prominence_db < prominence_db {
            continue;
        }
        found.push((
            peak.prominence_db,
            FittedBand {
                shape: Shape::Bell,
                freq_hz: hz,
                gain_db: -(peak.prominence_db * amount.clamp(0.0, 1.0)).min(24.0),
                q: peak.q,
            },
        ));
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.into_iter().take(most).map(|(_, band)| band).collect()
}

/// ⛔ **Where to cut the ends** — the assisted high and low pass: the lowest and highest
/// frequencies at which `spectrum` (`(Hz, dB)`, rising) comes within `below_db` of its loudest,
/// each a low cut and high cut at 12 dB/oct (Q √½) put there. `None` for an end the content
/// reaches.
#[must_use]
pub fn suggest_cuts(
    spectrum: &[(f64, f64)],
    below_db: f64,
) -> (Option<FittedBand>, Option<FittedBand>) {
    let loudest = spectrum
        .iter()
        .map(|(_, db)| *db)
        .fold(f64::NEG_INFINITY, f64::max);
    let floor = loudest - below_db.abs();
    let first = spectrum.iter().position(|(_, db)| *db >= floor);
    let last = spectrum.iter().rposition(|(_, db)| *db >= floor);
    let cut = |shape: Shape, freq_hz: f64| FittedBand {
        shape,
        freq_hz,
        gain_db: 0.0,
        q: core::f64::consts::FRAC_1_SQRT_2,
    };
    let low = first
        .filter(|at| *at > 0)
        .map(|at| cut(Shape::LowCut, spectrum[at].0 / 2.0_f64.sqrt()));
    let high = last
        .filter(|at| *at + 1 < spectrum.len())
        .map(|at| cut(Shape::HighCut, spectrum[at].0 * 2.0_f64.sqrt()));
    (low, high)
}

/// ⛔⛔ **Collisions between this instance's spectrum and another's** (D1): `out[i]` is set where
/// both level curves stand above `floor_db` and within `within_db` of each other at band `i`.
/// A comparison of two raw magnitude curves and nothing else.
pub fn collisions(
    this_db: &[f32],
    other_db: &[f32],
    floor_db: f32,
    within_db: f32,
    out: &mut [bool],
) {
    for ((slot, mine), theirs) in out.iter_mut().zip(this_db).zip(other_db) {
        *slot = *mine > floor_db && *theirs > floor_db && (mine - theirs).abs() <= within_db;
    }
}

/// ⛔ **A spectrum averaged over time**, as each instance's own analyser shows it: `average`
/// moved `share` (0–1) of the way to `now`, in dB.
pub fn average_into(average: &mut [f32], now: &[f32], share: f32) {
    let share = share.clamp(0.0, 1.0);
    for (slot, value) in average.iter_mut().zip(now) {
        *slot += (value - *slot) * share;
    }
}

/// The piano display's lowest key, A0, as a MIDI note.
pub const PIANO_LOWEST: i32 = 21;
/// Its highest, C8.
pub const PIANO_HIGHEST: i32 = 108;

/// A MIDI note's frequency (A4 = 69 = 440 Hz), fractional notes allowed.
#[must_use]
pub fn note_hz(note: f64) -> f64 {
    440.0 * ((note - 69.0) / 12.0).exp2()
}

/// ⛔ **The note at `freq_hz`** and how far off it, cents (−50 … +50).
#[must_use]
pub fn note_of(freq_hz: f64) -> (i32, f64) {
    let exact = 12.0f64.mul_add((freq_hz.max(1e-9) / 440.0).log2(), 69.0);
    let note = exact.round();
    #[allow(clippy::cast_possible_truncation)]
    let whole = note as i32;
    (whole, (exact - note) * 100.0)
}

/// ⛔ **A frequency snapped to the nearest key of the piano display** (A0 … C8).
#[must_use]
pub fn snap_to_note(freq_hz: f64) -> f64 {
    let (note, _) = note_of(freq_hz);
    note_hz(f64::from(note.clamp(PIANO_LOWEST, PIANO_HIGHEST)))
}

/// ⛔ **A note name typed as a frequency**: `A4`, `C#3`, `Eb2`, `f#-1` → Hz. `None` for anything
/// else.
#[must_use]
pub fn parse_note(text: &str) -> Option<f64> {
    let text = text.trim();
    let mut chars = text.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let base = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: &str = chars.as_str();
    let (shift, octave_text) = match rest.chars().next() {
        Some('#' | '♯') => (1, &rest[rest.chars().next()?.len_utf8()..]),
        Some('b' | '♭') => (-1, &rest[rest.chars().next()?.len_utf8()..]),
        _ => (0, rest),
    };
    let octave: i32 = octave_text.parse().ok()?;
    if !(-1..=9).contains(&octave) {
        return None;
    }
    let note = (octave + 1) * 12 + base + shift;
    Some(note_hz(f64::from(note)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn grid(points: usize) -> Vec<f64> {
        (0..points)
            .map(|k| {
                #[allow(clippy::cast_precision_loss)]
                let travel = k as f64 / (points - 1) as f64;
                20.0 * 1_000f64.powf(travel)
            })
            .collect()
    }

    #[test]
    fn a_sketch_follows_the_drawing_within_half_a_decibel() {
        // ⛔ TASK-621's Verify. A curve drawn as four bands would draw it: the sketch follows it
        // within 0.5 dB everywhere, with no more bands than drew it.
        let hz = grid(160);
        let drawn = [
            FittedBand {
                shape: Shape::LowShelf,
                freq_hz: 120.0,
                gain_db: 4.0,
                q: 0.707,
            },
            FittedBand {
                shape: Shape::Bell,
                freq_hz: 400.0,
                gain_db: -6.0,
                q: 2.0,
            },
            FittedBand {
                shape: Shape::Bell,
                freq_hz: 2_500.0,
                gain_db: 5.0,
                q: 1.0,
            },
            FittedBand {
                shape: Shape::HighShelf,
                freq_hz: 9_000.0,
                gain_db: -3.0,
                q: 0.707,
            },
        ];
        let target = bands_db(&drawn, &hz, RATE);
        let curve: Vec<(f64, f64)> = hz.iter().copied().zip(target.iter().copied()).collect();
        let bands = sketch(&curve, RATE, MOST_BANDS);
        let error = worst(&bands, &hz, &target, RATE);
        assert!(
            error <= SKETCH_TOLERANCE_DB,
            "{} bands, {error:.3} dB off: {bands:?}",
            bands.len()
        );
        assert!(
            bands.len() <= drawn.len(),
            "{} bands for a curve four drew: {bands:?}",
            bands.len()
        );
    }

    #[test]
    fn a_hand_drawn_curve_is_followed_too() {
        // A stroke no band drew: a smooth dip-and-lift, as a pointer would leave it.
        let hz = grid(140);
        let curve: Vec<(f64, f64)> = hz
            .iter()
            .map(|f| {
                let x = (f / 20.0).log2() / 1_000f64.log2();
                (
                    *f,
                    6.0 * (core::f64::consts::TAU * x).sin() * (1.0 - x) + 2.0 * x,
                )
            })
            .collect();
        let bands = sketch(&curve, RATE, MOST_BANDS);
        let target: Vec<f64> = curve.iter().map(|(_, db)| *db).collect();
        let error = worst(&bands, &hz, &target, RATE);
        assert!(
            error <= SKETCH_TOLERANCE_DB,
            "{} bands, {error:.3} dB off",
            bands.len()
        );
        // ⛔ D2: every band is an ordinary parametric band of the EQ.
        for band in &bands {
            assert!(matches!(
                band.shape,
                Shape::Bell | Shape::LowShelf | Shape::HighShelf | Shape::LowCut | Shape::HighCut
            ));
            assert!((20.0..=20_000.0).contains(&band.freq_hz));
            assert!((0.1..=18.0).contains(&band.q));
        }
    }

    #[test]
    fn a_match_brings_one_spectrum_to_the_other() {
        let hz = grid(120);
        // A "reference" brighter and thinner than "this".
        let this: Vec<(f64, f64)> = hz
            .iter()
            .map(|f| (*f, -20.0 - 3.0 * (f / 1_000.0).log2()))
            .collect();
        let reference: Vec<(f64, f64)> = hz
            .iter()
            .map(|f| {
                (
                    *f,
                    -20.0 - 3.0 * (f / 1_000.0).log2() + 4.0 * ((f / 6_000.0).log2() * 1.5).tanh(),
                )
            })
            .collect();
        let bands = match_bands(&reference, &this, 1.0, RATE);
        assert!(!bands.is_empty());
        let correction = bands_db(&bands, &hz, RATE);
        let curve = match_curve(&reference, &this, 2.0 / 3.0 - 0.5, 24.0);
        for ((_, want), got) in curve.iter().zip(&correction) {
            assert!(
                (want - got).abs() <= 0.5 + 1e-9,
                "matched {got:.2} against {want:.2}"
            );
        }
        // Less detail, fewer bands.
        assert!(match_bands(&reference, &this, 0.0, RATE).len() <= 1);
    }

    #[test]
    fn a_grab_finds_the_peak_and_its_width() {
        let hz = grid(400);
        let peak = FittedBand {
            shape: Shape::Bell,
            freq_hz: 3_150.0,
            gain_db: 12.0,
            q: 6.0,
        };
        let floor = bands_db(&[peak], &hz, RATE);
        let spectrum: Vec<(f64, f64)> = hz
            .iter()
            .zip(&floor)
            .map(|(f, db)| (*f, db - 40.0))
            .collect();
        let grabbed = grab(&spectrum, 2_800.0, 0.5).expect("a peak");
        assert!(
            (grabbed.freq_hz / 3_150.0).log2().abs() < 0.03,
            "{grabbed:?}"
        );
        assert!((grabbed.prominence_db - 12.0).abs() < 0.5, "{grabbed:?}");
        assert!(grabbed.q > 2.0, "{grabbed:?}");
    }

    #[test]
    fn resonances_are_found_and_the_ends_suggested() {
        let hz = grid(500);
        let rings = [
            FittedBand {
                shape: Shape::Bell,
                freq_hz: 450.0,
                gain_db: 9.0,
                q: 8.0,
            },
            FittedBand {
                shape: Shape::Bell,
                freq_hz: 3_200.0,
                gain_db: 14.0,
                q: 12.0,
            },
            FittedBand {
                shape: Shape::Bell,
                freq_hz: 9_000.0,
                gain_db: 2.0,
                q: 10.0,
            },
        ];
        let body = [
            FittedBand {
                shape: Shape::LowCut,
                freq_hz: 80.0,
                gain_db: 0.0,
                q: 0.707,
            },
            FittedBand {
                shape: Shape::HighCut,
                freq_hz: 6_000.0,
                gain_db: 0.0,
                q: 0.707,
            },
        ];
        let mut all = rings.to_vec();
        all.extend(body);
        let spectrum: Vec<(f64, f64)> = hz
            .iter()
            .copied()
            .zip(bands_db(&all, &hz, RATE).into_iter().map(|db| db - 30.0))
            .collect();
        let found = find_resonances(&spectrum, 6.0, 0.5, 8);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            (found[0].freq_hz / 3_200.0).log2().abs() < 0.03
                && (found[0].gain_db + 7.0).abs() < 0.6,
            "{found:?}"
        );
        assert!((found[1].freq_hz / 450.0).log2().abs() < 0.03, "{found:?}");
        let (low, high) = suggest_cuts(&spectrum, 30.0);
        let (low, high) = (low.expect("a low cut"), high.expect("a high cut"));
        assert!(low.freq_hz > 15.0 && low.freq_hz < 80.0, "{low:?}");
        assert!(high.freq_hz > 6_000.0, "{high:?}");
    }

    #[test]
    fn a_collision_is_two_levels_close_together_and_nothing_else() {
        // ⛔⛔ D1's pin: a raw comparison of two level curves, band by band. A loud other track
        // under a quiet one 20 dB apart is no collision (no masking model says it should be);
        // two curves at the same level are one, wherever both stand above the floor; and
        // nothing below the floor collides whatever the other does.
        let this = [-30.0_f32, -30.0, -90.0, -20.0, -50.0];
        let other = [-31.0_f32, -10.0, -90.0, -25.0, -49.0];
        let mut out = [false; 5];
        collisions(&this, &other, -80.0, 6.0, &mut out);
        assert_eq!(out, [true, false, false, true, true]);
        // It is pointwise: moving one band moves only its own mark.
        let mut moved = other;
        moved[0] = -60.0;
        let mut again = [false; 5];
        collisions(&this, &moved, -80.0, 6.0, &mut again);
        assert_eq!(again, [false, false, false, true, true]);
    }

    #[test]
    fn the_piano_names_its_notes() {
        assert!((note_hz(69.0) - 440.0).abs() < 1e-9);
        assert_eq!(note_of(440.0), (69, 0.0));
        let (note, cents) = note_of(445.0);
        assert_eq!(note, 69);
        assert!((cents - 19.56).abs() < 0.1, "{cents}");
        assert!((snap_to_note(450.0) - 440.0).abs() < 1e-9);
        assert!(
            (snap_to_note(5.0) - note_hz(21.0)).abs() < 1e-9,
            "below A0 snaps to A0"
        );
        assert!(
            (snap_to_note(9_000.0) - note_hz(108.0)).abs() < 1e-9,
            "above C8 snaps to C8"
        );
        assert!((parse_note("A4").expect("a note") - 440.0).abs() < 1e-9);
        assert!((parse_note("c#3").expect("a note") - note_hz(49.0)).abs() < 1e-9);
        assert!((parse_note("Eb2").expect("a note") - note_hz(39.0)).abs() < 1e-9);
        assert!(parse_note("H2").is_none());
        assert!(parse_note("A").is_none());
    }
}
