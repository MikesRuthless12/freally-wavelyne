//! ⛔⛔ **WHAT A SUGGESTION HEARS, AND THE RULES IT READS IT BY** — Wavelyne's TASK-420 (PRD
//! FR-128; Freally Handscore's planned TASK-408 and TASK-409, its FR-183 and FR-184, never built
//! there).
//!
//! ▶ Every effect card measures what it is given and suggests a setting; *Mix it for me* sets the
//! whole mix. This is the measuring half, and the arithmetic the rules read it with — **by rule
//! and measurement, no model** (the charter, rule 2): a spectrum, a history of levels and three
//! sums of the channels. ⛔ **The same samples give the same [`Measurement`], bit for bit, every
//! time**: nothing reads a clock, nothing is random, every sum runs in one order.
//!
//! **Offline.** A part is rendered (`wavelyne-app`'s `suggest::listen`), held and measured here
//! once; nothing here is near the audio thread, and [`measure`] allocates what it needs.
//!
//! ## What is measured
//!
//! - **The levels**: every 10 ms window's RMS, dBFS (both channels' mean square). Their
//!   percentiles over the windows where the part plays say where its loud moments, its body and
//!   its floor are — a compressor's threshold and a gate's are read from them.
//! - **The long-term spectrum**: [`FFT_SIZE`]-point Hann frames, half overlapped, each frame's
//!   power averaged over the frames where the part plays, read in the 1/6-octave bands of
//!   [`crate::analysis`]. ⚠ **And how often each band stands out of its own frame** (its
//!   persistence): a resonance is there whatever is played, a note's harmonic only while that
//!   note sounds — so a band must stand out of the average AND of most frames to be called a
//!   resonance.
//! - **The sibilance**: the 4–12 kHz band's level every window against the whole. A window whose
//!   top carries nearly all of its energy is sibilant; the spectrum of those windows says where
//!   the hiss sits.
//! - **The stereo field**: the mid's power, the side's and their cross term. The correlation at
//!   any width follows from those three numbers exactly ([`StereoField::correlation_at`]).
//! - **The loudness**: BS.1770-5's integrated loudness and true peak ([`crate::loudness::measure`]).

use std::ops::Range;

use crate::analysis::{band_centre_hz, power_db, Spectrum, BANDS};
use crate::biquad::{Design, Shape, State};
use crate::loudness::measure as loudness;
use crate::util::FLOOR_DB;

/// The long-term spectrum's size: 8,192 points, 5.9 Hz a bin at 48 kHz, fine enough to place a
/// resonance within a twelfth of an octave from about 70 Hz up.
pub const FFT_SIZE: usize = 8192;

/// How far one frame of the long-term spectrum moves on: half a frame.
pub const HOP: usize = FFT_SIZE / 2;

/// The sibilance spectrum's size: 2,048 points (43 ms at 48 kHz), about a sibilant's length.
pub const SIBILANCE_FFT: usize = 2048;

/// A level window's length, ms.
pub const WINDOW_MS: f32 = 10.0;

/// ⛔ **A window quieter than this is not the part playing**, dBFS: its floor, a pause, a tail.
pub const PLAYING_DB: f32 = -60.0;

/// A window quieter than this is digital silence, dBFS: not even a noise floor.
pub const SILENCE_DB: f32 = -100.0;

/// The band a sibilant lives in, Hz.
pub const SIBILANCE_HZ: (f32, f32) = (4_000.0, 12_000.0);

/// ⛔ **A window is sibilant when its top is within this of its whole**, dB: a vowel's top sits
/// 20–30 dB under it, an "s" a few.
pub const SIBILANT_WITHIN_DB: f32 = 6.0;

/// Where a resonance is looked for, Hz: under it is a part's body, over it its air.
pub const RESONANCE_HZ: (f32, f32) = (150.0, 10_000.0);

/// ⛔ **How far a band must stand over its octave's median, in the long-term spectrum, to be a
/// resonance**, dB.
pub const RESONANCE_DB: f32 = 8.0;

/// How far a band must stand over its octave's median in one frame to count for its
/// persistence, dB.
pub const STANDS_OUT_DB: f32 = 6.0;

/// ⛔ **The share of the playing frames a resonance must stand out in**: a harmonic of one note
/// of a melody does not.
pub const PERSISTENCE: f32 = 0.5;

/// The band mud lives in, Hz.
pub const MUD_HZ: (f32, f32) = (200.0, 500.0);

/// ⛔ **How far the mud band must stand over the octaves either side of it**, dB.
pub const MUD_DB: f32 = 4.0;

/// The low end, Hz: below it a part is felt more than heard, and it should be mono.
pub const LOW_END_HZ: f32 = 120.0;

/// How many bands either side a band's neighbourhood reaches: an octave.
const NEIGHBOURHOOD: usize = 6;

/// ⛔ **How far under the loudest band of its long-term spectrum a band may sit and still be
/// the part's own sound**, dB: where the part begins is the lowest band within it.
pub const BODY_DB: f32 = 18.0;

/// ⛔ **The highest a suggested floor goes**, Hz: a cut above it shapes the sound, it does not
/// clear rumble.
pub const FLOOR_MAX_HZ: f32 = 300.0;

/// ⛔ **How far a window must rise over the quietest of the three before it to start a note**,
/// dB.
pub const ONSET_DB: f32 = 6.0;

/// The shortest gap between two onsets, seconds: closer than this is one note.
const ONSET_GAP_S: f32 = 0.05;

/// The 1/6-octave band's edges: a twelfth of an octave either side of its centre.
fn band_edges(i: usize) -> (f32, f32) {
    let centre = band_centre_hz(i);
    let edge = 10f32.powf(1.0 / 40.0);
    (centre / edge, centre * edge)
}

/// `p` (0 … 1) of `values`, by the nearest rank of a sorted copy. Empty: [`FLOOR_DB`].
#[must_use]
pub fn percentile_of(values: &[f32], p: f32) -> f32 {
    if values.is_empty() {
        return FLOOR_DB;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let at = ((sorted.len() - 1) as f32 * p.clamp(0.0, 1.0)).round() as usize;
    sorted[at.min(sorted.len() - 1)]
}

/// The median of `values` (empty: [`FLOOR_DB`]).
fn median(values: &mut [f32]) -> f32 {
    if values.is_empty() {
        return FLOOR_DB;
    }
    values.sort_by(f32::total_cmp);
    let mid = values.len() / 2;
    if values.len().is_multiple_of(2) {
        0.5 * (values[mid - 1] + values[mid])
    } else {
        values[mid]
    }
}

/// Power (a full-scale sine: 1) as dB, floored — the spectrum's own [`power_db`], an infinite
/// power (a part that is not a finite number) read as the floor too.
fn db(power: f64) -> f32 {
    if power.is_finite() {
        power_db(power)
    } else {
        FLOOR_DB
    }
}

/// ⛔ **The stereo field, as three sums**: the mid's mean square, the side's and their cross term
/// (`m = (l + r) / 2`, `s = (l − r) / 2`). Every correlation at every width follows from them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StereoField {
    /// The mid's mean square.
    pub mid: f64,
    /// The side's mean square.
    pub side: f64,
    /// The mean of mid × side.
    pub cross: f64,
    /// The low end's correlation (below [`LOW_END_HZ`]), −1 … +1; 1 where it is silent.
    pub low_correlation: f32,
}

impl StereoField {
    /// ⛔ **The channels' correlation with the side scaled by `width`** (0 mono, 1 as it is, 2 the
    /// side doubled) — `l = m + w·s`, `r = m − w·s`, the studio's width exactly. Silence: 1.
    #[must_use]
    pub fn correlation_at(&self, width: f64) -> f32 {
        let side = width * width * self.side;
        let lr = self.mid - side;
        let ll = self.mid + 2.0 * width * self.cross + side;
        let rr = self.mid - 2.0 * width * self.cross + side;
        let norm = (ll * rr).sqrt();
        if norm > 1e-20 && norm.is_finite() {
            #[allow(clippy::cast_possible_truncation)]
            let correlation = (lr / norm).clamp(-1.0, 1.0) as f32;
            correlation
        } else {
            1.0
        }
    }

    /// The correlation as it is.
    #[must_use]
    pub fn correlation(&self) -> f32 {
        self.correlation_at(1.0)
    }

    /// ⛔ **The same field with one channel's polarity turned over**: the mid and the side swap.
    #[must_use]
    pub fn inverted(&self) -> Self {
        Self {
            mid: self.side,
            side: self.mid,
            cross: self.cross,
            low_correlation: -self.low_correlation,
        }
    }

    /// ⛔ **The widest width, at most `current`, whose correlation is at least `floor`** — found
    /// by stepping down a percent at a time, so the same field always gives the same answer.
    /// `None` when `current` already reaches `floor` (nothing to change), or when not even mono
    /// does (a field that is all side: its polarity is the fix, not its width).
    #[must_use]
    pub fn widest_safe(&self, current: f64, floor: f32) -> Option<f64> {
        if self.correlation_at(current) >= floor {
            return None;
        }
        if self.mid <= 1e-20 {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let mut percent = (current * 100.0).floor().max(0.0) as u32;
        loop {
            let width = f64::from(percent) / 100.0;
            if self.correlation_at(width) >= floor {
                return Some(width);
            }
            if percent == 0 {
                return None;
            }
            percent -= 1;
        }
    }
}

/// ⛔ **A resonance found**: where, how far it stands over its octave, and how narrow it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resonance {
    /// Its frequency, Hz (the loudest bin of its band, interpolated).
    pub hz: f32,
    /// How far its band stands over its octave's median in the long-term spectrum, dB.
    pub excess_db: f32,
    /// The bell that takes it out: its Q (2 … 10), from how many bands it spreads over.
    pub q: f32,
    /// The share of the playing frames it stood out in, 0 … 1.
    pub persistence: f32,
}

impl Resonance {
    /// ⛔ **The cut that takes it back to its neighbours**: its excess less 2 dB (a resonance is
    /// part of a sound; levelled, not dug out), 3 … 12 dB, rounded to half a dB, as a negative
    /// gain.
    #[must_use]
    pub fn cut_db(&self) -> f32 {
        -((self.excess_db - 2.0).clamp(3.0, 12.0) * 2.0).round() / 2.0
    }
}

/// ⛔ **Mud found**: the 200–500 Hz band standing over the octaves either side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mud {
    /// The hottest 1/6-octave band's centre inside it, Hz.
    pub hz: f32,
    /// How far the band stands over its neighbours, dB.
    pub excess_db: f32,
}

impl Mud {
    /// The wide cut: its excess, at most 6 dB, rounded to half a dB, as a negative gain.
    #[must_use]
    pub fn cut_db(&self) -> f32 {
        -(self.excess_db.clamp(2.0, 6.0) * 2.0).round() / 2.0
    }
}

/// ⛔ **The sibilance found**: where it sits, and how much of the part it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sibilance {
    /// The peak of the sibilant windows' spectrum inside [`SIBILANCE_HZ`], Hz.
    pub hz: f32,
    /// How many windows were sibilant.
    pub windows: usize,
    /// Their share of the playing windows, 0 … 1.
    pub share: f32,
    /// The sibilant windows' top band, in the mean of their power, dBFS.
    pub level_db: f32,
}

/// ⛔⛔ **EVERYTHING A SUGGESTION READS ABOUT A PART** — see the module note.
#[derive(Clone, Debug, PartialEq)]
pub struct Measurement {
    /// Its rate.
    pub sample_rate: f32,
    /// Its length, frames.
    pub frames: usize,
    /// A level window's length, frames.
    pub window: usize,
    /// ⛔ Every window's RMS, dBFS, in order.
    pub levels: Vec<f32>,
    /// Every window's top band (4–12 kHz), dBFS, in order.
    pub top_levels: Vec<f32>,
    /// ⛔ Which windows are sibilant, in order.
    pub sibilant: Vec<bool>,
    /// The long-term spectrum's 1/6-octave bands, dB (the power mean of the playing frames).
    pub bands: [f32; BANDS],
    /// Each band's persistence: the share of the playing frames it stood out of, 0 … 1.
    pub persistence: [f32; BANDS],
    /// The long-term spectrum's bins, dB, for placing a frequency within a band.
    pub spectrum: Vec<f32>,
    /// The sibilant windows' spectrum's bins ([`SIBILANCE_FFT`] points), dB.
    pub sibilant_spectrum: Vec<f32>,
    /// The same, in 1/6-octave bands, dB: where the hiss sits is its loudest band.
    pub sibilant_bands: [f32; BANDS],
    /// The long-term spectrum's total energy below each band's lower edge, as a share of all of
    /// it, dB — the rumble under a floor is read from it.
    below: [f32; BANDS],
    /// The stereo field.
    pub stereo: StereoField,
    /// Its integrated loudness, LUFS.
    pub integrated: f32,
    /// Its true peak, dBTP.
    pub true_peak: f32,
    /// Its loudest sample, dBFS.
    pub sample_peak: f32,
}

/// ⛔⛔ **A PART, MEASURED** — `left` and `right` at `sample_rate` (the shorter channel's length).
#[must_use]
pub fn measure(left: &[f32], right: &[f32], sample_rate: f32) -> Measurement {
    let frames = left.len().min(right.len());
    let (left, right) = (&left[..frames], &right[..frames]);
    let window = window_of(sample_rate);
    let (levels, top_levels) = levels_and_tops(left, right, window, sample_rate);
    let sibilant = sibilant_windows(&levels, &top_levels);
    let long = long_term(left, right, sample_rate);
    let (sibilant_spectrum, sibilant_bands) =
        sibilance_spectrum(left, right, window, &sibilant, sample_rate);
    let loud = loudness(left, right, sample_rate);
    Measurement {
        sample_rate,
        frames,
        window,
        levels,
        top_levels,
        sibilant,
        bands: long.bands,
        persistence: long.persistence,
        spectrum: long.spectrum,
        sibilant_spectrum,
        sibilant_bands,
        below: long.below,
        stereo: stereo_field(left, right, sample_rate),
        integrated: loud.integrated,
        true_peak: loud.true_peak_db,
        sample_peak: loud.sample_peak_db,
    }
}

/// A level window's length at `sample_rate`, frames.
fn window_of(sample_rate: f32) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let window = ((sample_rate * WINDOW_MS / 1000.0).round() as usize).max(1);
    window
}

/// ⛔ **Every 10 ms window's RMS and its top band's (4–12 kHz)**, dBFS, in order — what
/// [`measure`] reads them from, alone: how a de-esser's work is read on what it put out.
#[must_use]
pub fn window_levels(left: &[f32], right: &[f32], sample_rate: f32) -> (Vec<f32>, Vec<f32>) {
    let frames = left.len().min(right.len());
    levels_and_tops(
        &left[..frames],
        &right[..frames],
        window_of(sample_rate),
        sample_rate,
    )
}

/// ⛔ **Which windows are sibilant**, from their levels and their tops ([`window_levels`]): the
/// part playing, its top within [`SIBILANT_WITHIN_DB`] of its whole.
#[must_use]
pub fn sibilant_windows(levels: &[f32], tops: &[f32]) -> Vec<bool> {
    levels
        .iter()
        .zip(tops)
        .map(|(&level, &top)| level >= PLAYING_DB && top >= level - SIBILANT_WITHIN_DB)
        .collect()
}

/// ⛔ **The power mean of `levels` (dB) over the windows `mask` marks**, dBFS — how a de-esser's
/// work is read: the same windows, before and after. None marked: the floor.
#[must_use]
pub fn power_mean_over(levels: &[f32], mask: &[bool]) -> f32 {
    let (mut sum, mut count) = (0.0f64, 0usize);
    for (&level, _) in levels.iter().zip(mask).filter(|(_, &is)| is) {
        sum += 10f64.powf(f64::from(level) / 10.0);
        count += 1;
    }
    #[allow(clippy::cast_precision_loss)]
    db(sum / count.max(1) as f64)
}

/// Every window's RMS and its top band's (two 12 dB high-passes at 4 kHz), dBFS.
fn levels_and_tops(
    left: &[f32],
    right: &[f32],
    window: usize,
    sample_rate: f32,
) -> (Vec<f32>, Vec<f32>) {
    let high = Design::new(Shape::HighPass, SIBILANCE_HZ.0, 0.707, 0.0, sample_rate);
    let mut states = [State::default(); 4];
    let mut levels = Vec::with_capacity(left.len() / window + 1);
    let mut tops = Vec::with_capacity(left.len() / window + 1);
    for (l, r) in left.chunks(window).zip(right.chunks(window)) {
        let (mut all, mut top) = (0.0f64, 0.0f64);
        for (&a, &b) in l.iter().zip(r) {
            all += f64::from(a) * f64::from(a) + f64::from(b) * f64::from(b);
            let [first_l, second_l, first_r, second_r] = &mut states;
            let a = second_l.run(&high, first_l.run(&high, a));
            let b = second_r.run(&high, first_r.run(&high, b));
            top += f64::from(a) * f64::from(a) + f64::from(b) * f64::from(b);
        }
        #[allow(clippy::cast_precision_loss)]
        let count = (2 * l.len()) as f64;
        levels.push(db(all / count));
        tops.push(db(top / count));
    }
    (levels, tops)
}

/// What the long-term spectrum yields.
struct LongTerm {
    bands: [f32; BANDS],
    persistence: [f32; BANDS],
    spectrum: Vec<f32>,
    below: [f32; BANDS],
}

/// Each band's level, dB: the power mean of `power`'s bins inside it (a band narrower than a bin:
/// the nearest bin).
fn band_levels(power: &[f64], bin_hz: f32) -> [f32; BANDS] {
    let mut levels = [FLOOR_DB; BANDS];
    for (i, level) in levels.iter_mut().enumerate() {
        let (lo, hi) = band_edges(i);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let first = (lo / bin_hz).ceil() as usize;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let last = ((hi / bin_hz).ceil() as usize).min(power.len());
        let band = if first < last {
            #[allow(clippy::cast_precision_loss)]
            let count = (last - first) as f64;
            power[first..last].iter().sum::<f64>() / count
        } else {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let nearest = ((band_centre_hz(i) / bin_hz).round() as usize).min(power.len() - 1);
            power[nearest]
        };
        *level = db(band);
    }
    levels
}

/// ⛔ **A band's octave**: the median of the bands within [`NEIGHBOURHOOD`] of it, less it and
/// its two neighbours (a resonance a band and a half wide does not raise its own reference).
fn neighbourhood_median(levels: &[f32; BANDS], i: usize, scratch: &mut Vec<f32>) -> f32 {
    scratch.clear();
    let from = i.saturating_sub(NEIGHBOURHOOD);
    let to = (i + NEIGHBOURHOOD).min(BANDS - 1);
    for (j, &level) in levels.iter().enumerate().take(to + 1).skip(from) {
        if j + 1 < i || j > i + 1 {
            scratch.push(level);
        }
    }
    median(scratch)
}

/// The long-term spectrum, its bands, each band's persistence and the energy below each band.
fn long_term(left: &[f32], right: &[f32], sample_rate: f32) -> LongTerm {
    let mut spectrum = Spectrum::new(FFT_SIZE);
    let bins = spectrum.bins();
    #[allow(clippy::cast_precision_loss)]
    let bin_hz = sample_rate / FFT_SIZE as f32;
    let mut sum = vec![0.0f64; bins];
    let mut mono = vec![0.0f32; FFT_SIZE];
    let mut stood = [0usize; BANDS];
    let mut scratch = Vec::with_capacity(2 * NEIGHBOURHOOD + 1);
    let mut playing = 0usize;
    let mut start = 0usize;
    while start < left.len() {
        let end = (start + FFT_SIZE).min(left.len());
        let mut energy = 0.0f64;
        for (m, (&l, &r)) in mono
            .iter_mut()
            .zip(left[start..end].iter().zip(&right[start..end]))
        {
            *m = 0.5 * (l + r);
            energy += f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r);
        }
        let filled = end - start;
        mono[filled..].fill(0.0);
        #[allow(clippy::cast_precision_loss)]
        let frame_level = db(energy / (2 * filled.max(1)) as f64);
        if frame_level >= PLAYING_DB {
            playing += 1;
            let power = spectrum.power(&mono);
            for (total, &p) in sum.iter_mut().zip(power) {
                *total += p;
            }
            let frame_db = band_levels(power, bin_hz);
            for (i, count) in stood.iter_mut().enumerate() {
                if frame_db[i] - neighbourhood_median(&frame_db, i, &mut scratch) >= STANDS_OUT_DB {
                    *count += 1;
                }
            }
        }
        if end == left.len() {
            break;
        }
        start += HOP;
    }
    #[allow(clippy::cast_precision_loss)]
    let frames = playing.max(1) as f64;
    for total in &mut sum {
        *total /= frames;
    }
    let bands = band_levels(&sum, bin_hz);
    let mut persistence = [0.0f32; BANDS];
    if playing > 0 {
        for (share, &count) in persistence.iter_mut().zip(&stood) {
            #[allow(clippy::cast_precision_loss)]
            let value = count as f32 / playing as f32;
            *share = value;
        }
    }
    let total: f64 = sum.iter().skip(1).sum();
    let mut below = [FLOOR_DB; BANDS];
    for (i, share) in below.iter_mut().enumerate() {
        let (lo, _) = band_edges(i);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let last = ((lo / bin_hz).ceil() as usize).min(sum.len());
        let under: f64 = sum.iter().take(last).skip(1).sum();
        *share = if total > 0.0 {
            db(under / total)
        } else {
            FLOOR_DB
        };
    }
    LongTerm {
        bands,
        persistence,
        spectrum: sum.iter().map(|&p| db(p)).collect(),
        below,
    }
}

/// The sibilant windows' mean spectrum, dB, and its bands: a [`SIBILANCE_FFT`]-point frame
/// centred on each.
fn sibilance_spectrum(
    left: &[f32],
    right: &[f32],
    window: usize,
    sibilant: &[bool],
    sample_rate: f32,
) -> (Vec<f32>, [f32; BANDS]) {
    let mut spectrum = Spectrum::new(SIBILANCE_FFT);
    let mut sum = vec![0.0f64; spectrum.bins()];
    let mut frame = vec![0.0f32; SIBILANCE_FFT];
    let mut count = 0usize;
    for (at, _) in sibilant.iter().enumerate().filter(|(_, &is)| is) {
        let centre = at * window + window / 2;
        let start = centre.saturating_sub(SIBILANCE_FFT / 2);
        let end = (start + SIBILANCE_FFT).min(left.len());
        frame.fill(0.0);
        for (f, (&l, &r)) in frame
            .iter_mut()
            .zip(left[start..end].iter().zip(&right[start..end]))
        {
            *f = 0.5 * (l + r);
        }
        for (total, &p) in sum.iter_mut().zip(spectrum.power(&frame)) {
            *total += p;
        }
        count += 1;
    }
    #[allow(clippy::cast_precision_loss)]
    let count = count.max(1) as f64;
    for total in &mut sum {
        *total /= count;
    }
    #[allow(clippy::cast_precision_loss)]
    let bin_hz = sample_rate / SIBILANCE_FFT as f32;
    let bands = band_levels(&sum, bin_hz);
    (sum.iter().map(|&p| db(p)).collect(), bands)
}

/// The mid's, the side's and the cross mean squares, and the low end's correlation.
fn stereo_field(left: &[f32], right: &[f32], sample_rate: f32) -> StereoField {
    let low = Design::new(Shape::LowPass, LOW_END_HZ, 0.707, 0.0, sample_rate);
    let mut states = [State::default(); 4];
    let (mut mm, mut ss, mut ms) = (0.0f64, 0.0f64, 0.0f64);
    let (mut lr, mut ll, mut rr) = (0.0f64, 0.0f64, 0.0f64);
    for (&l, &r) in left.iter().zip(right) {
        let (m, s) = (
            0.5 * (f64::from(l) + f64::from(r)),
            0.5 * (f64::from(l) - f64::from(r)),
        );
        mm += m * m;
        ss += s * s;
        ms += m * s;
        let [first_l, second_l, first_r, second_r] = &mut states;
        let a = f64::from(second_l.run(&low, first_l.run(&low, l)));
        let b = f64::from(second_r.run(&low, first_r.run(&low, r)));
        lr += a * b;
        ll += a * a;
        rr += b * b;
    }
    #[allow(clippy::cast_precision_loss)]
    let n = left.len().max(1) as f64;
    let norm = (ll * rr).sqrt();
    #[allow(clippy::cast_possible_truncation)]
    let low_correlation = if norm > 1e-20 {
        (lr / norm).clamp(-1.0, 1.0) as f32
    } else {
        1.0
    };
    StereoField {
        mid: mm / n,
        side: ss / n,
        cross: ms / n,
        low_correlation,
    }
}

impl Measurement {
    /// The levels of the windows where the part plays.
    fn playing_levels(&self) -> Vec<f32> {
        self.levels
            .iter()
            .copied()
            .filter(|&level| level >= PLAYING_DB)
            .collect()
    }

    /// How many windows the part plays in.
    #[must_use]
    pub fn playing(&self) -> usize {
        self.levels
            .iter()
            .filter(|&&level| level >= PLAYING_DB)
            .count()
    }

    /// ⛔ **Whether there is anything to measure**: a part that plays for at least a tenth of a
    /// second.
    #[must_use]
    pub fn heard(&self) -> bool {
        self.playing() >= 10
    }

    /// `p` (0 … 1) of the playing windows' levels, dBFS.
    #[must_use]
    pub fn percentile(&self, p: f32) -> f32 {
        percentile_of(&self.playing_levels(), p)
    }

    /// ⛔ **How far its loud moments stand over its body**, dB: the 99th percentile of the playing
    /// windows over their median. A compressor's ratio is read from it.
    #[must_use]
    pub fn crest_db(&self) -> f32 {
        let levels = self.playing_levels();
        (percentile_of(&levels, 0.99) - percentile_of(&levels, 0.5)).max(0.0)
    }

    /// ⛔ **Its noise floor and its body**, dBFS: the 10th and 90th percentiles of every window
    /// that is not digital silence. A gate's threshold sits between them.
    #[must_use]
    pub fn floor_and_body(&self) -> (f32, f32) {
        let levels: Vec<f32> = self
            .levels
            .iter()
            .copied()
            .filter(|&level| level > SILENCE_DB)
            .collect();
        (percentile_of(&levels, 0.1), percentile_of(&levels, 0.9))
    }

    /// The loudest band of the long-term spectrum (the lower on a tie).
    fn loudest_band(&self) -> usize {
        (0..BANDS)
            .max_by(|&a, &b| self.bands[a].total_cmp(&self.bands[b]).then(b.cmp(&a)))
            .unwrap_or(0)
    }

    /// ⛔⛔ **THE PART'S OWN FLOOR**, Hz — measured, never looked up by what the part is (US
    /// 9,304,988 B2: settings from stored records picked by what the audio is): the lowest band
    /// of its long-term spectrum within [`BODY_DB`] of its loudest is where its sound begins,
    /// and the floor sits half an octave under that band's lower edge — below it is not the
    /// part. Never over [`FLOOR_MAX_HZ`].
    #[must_use]
    pub fn floor_hz(&self) -> f32 {
        let top = self.bands[self.loudest_band()];
        let first = (0..BANDS)
            .find(|&i| self.bands[i] >= top - BODY_DB)
            .unwrap_or(0);
        (band_edges(first).0 / std::f32::consts::SQRT_2).min(FLOOR_MAX_HZ)
    }

    /// ⛔ **Whether its weight sits in the low end**: over half its energy under
    /// [`LOW_END_HZ`]. Its boom is then its job, not a fault.
    #[must_use]
    pub fn lives_low(&self) -> bool {
        self.share_below(LOW_END_HZ) >= -3.0
    }

    /// The centre of the loudest band of its long-term spectrum, Hz.
    #[must_use]
    pub fn loudest_hz(&self) -> f32 {
        band_centre_hz(self.loudest_band())
    }

    /// ⛔⛔ **THE PART'S OWN PULSE**, seconds — the mean gap between its onsets: a playing
    /// window [`ONSET_DB`] over the quietest of the three before it, at least
    /// [`ONSET_GAP_S`] after the last. `None` under two onsets: a part that holds.
    #[must_use]
    pub fn onset_gap(&self) -> Option<f32> {
        #[allow(clippy::cast_precision_loss)]
        let window_s = self.window as f32 / self.sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let apart = (ONSET_GAP_S / window_s).ceil() as usize;
        let mut onsets: Vec<usize> = Vec::new();
        for at in 3..self.levels.len() {
            let level = self.levels[at];
            if level < PLAYING_DB {
                continue;
            }
            let before = self.levels[at - 3..at]
                .iter()
                .copied()
                .fold(f32::INFINITY, f32::min);
            if level - before >= ONSET_DB && onsets.last().is_none_or(|&last| at - last >= apart) {
                onsets.push(at);
            }
        }
        let (&first, &last) = (onsets.first()?, onsets.last()?);
        if onsets.len() < 2 {
            return None;
        }
        #[allow(clippy::cast_precision_loss)]
        let gaps = (onsets.len() - 1) as f32;
        #[allow(clippy::cast_precision_loss)]
        let span = (last - first) as f32;
        Some(span * window_s / gaps)
    }

    /// ⛔ **The long-term spectrum's share below `hz`**, dB of the whole (−3: half of it).
    #[must_use]
    pub fn share_below(&self, hz: f32) -> f32 {
        let i = (0..BANDS)
            .find(|&i| band_edges(i).0 >= hz)
            .unwrap_or(BANDS - 1);
        self.below[i]
    }

    /// ⛔ **The long-term spectrum's share from `lo` to `hi`**, dB of the whole.
    #[must_use]
    pub fn share_between(&self, lo: f32, hi: f32) -> f32 {
        let under = |hz: f32| 10f64.powf(f64::from(self.share_below(hz)) / 10.0);
        db((under(hi) - under(lo)).max(0.0))
    }

    /// The loudest bin's frequency of `spectrum` (`size` points) from `lo` to `hi` Hz, refined
    /// between its neighbours by a parabola through their levels.
    fn peak_hz(&self, spectrum: &[f32], size: usize, lo: f32, hi: f32) -> Option<f32> {
        #[allow(clippy::cast_precision_loss)]
        let bin_hz = self.sample_rate / size as f32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let first = ((lo / bin_hz).floor() as usize).max(1);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let last = ((hi / bin_hz).ceil() as usize).min(spectrum.len().saturating_sub(2));
        let k =
            (first..=last).max_by(|&a, &b| spectrum[a].total_cmp(&spectrum[b]).then(b.cmp(&a)))?;
        let (a, b, c) = (spectrum[k - 1], spectrum[k], spectrum[k + 1]);
        let bend = a - 2.0 * b + c;
        let shift = if bend.abs() > 1e-6 {
            (0.5 * (a - c) / bend).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        #[allow(clippy::cast_precision_loss)]
        Some((k as f32 + shift) * bin_hz)
    }

    /// ⛔⛔ **THE WORST RESONANCE, IF THERE IS ONE** — a band in [`RESONANCE_HZ`] standing at
    /// least [`RESONANCE_DB`] over its octave's median in the long-term spectrum, and out of its
    /// own frame in at least [`PERSISTENCE`] of the playing frames; the one standing furthest
    /// (the lower band on a tie). Its frequency is its loudest bin's; its Q from how many bands it
    /// spreads over (each within 3 dB of it).
    #[must_use]
    pub fn resonance(&self) -> Option<Resonance> {
        let mut scratch = Vec::with_capacity(2 * NEIGHBOURHOOD + 1);
        let excess: Vec<f32> = (0..BANDS)
            .map(|i| self.bands[i] - neighbourhood_median(&self.bands, i, &mut scratch))
            .collect();
        let found = (0..BANDS)
            .filter(|&i| {
                let centre = band_centre_hz(i);
                centre >= RESONANCE_HZ.0
                    && centre <= RESONANCE_HZ.1
                    && excess[i] >= RESONANCE_DB
                    && self.persistence[i] >= PERSISTENCE
            })
            .max_by(|&a, &b| excess[a].total_cmp(&excess[b]).then(b.cmp(&a)))?;
        let within = excess[found] - 3.0;
        let left = (0..found)
            .rev()
            .take_while(|&j| excess[j] >= within)
            .count();
        let right = (found + 1..BANDS)
            .take_while(|&j| excess[j] >= within)
            .count();
        #[allow(clippy::cast_precision_loss)]
        let octaves = (1 + left + right) as f32 / 6.0;
        let span = 2f32.powf(octaves);
        let q = (span.sqrt() / (span - 1.0)).clamp(2.0, 10.0);
        let (lo, hi) = band_edges(found);
        let hz = self.peak_hz(&self.spectrum, FFT_SIZE, lo / 1.06, hi * 1.06)?;
        Some(Resonance {
            hz,
            excess_db: excess[found],
            q: (q * 10.0).round() / 10.0,
            persistence: self.persistence[found],
        })
    }

    /// ⛔ **Mud, if there is any**: the mean of the bands in [`MUD_HZ`] standing at least
    /// [`MUD_DB`] over the mean of the octaves either side of it (100–200 Hz and 500–1,000 Hz).
    #[must_use]
    pub fn mud(&self) -> Option<Mud> {
        let mean_of = |lo: f32, hi: f32| -> Option<f32> {
            let inside: Vec<f32> = (0..BANDS)
                .filter(|&i| (lo..hi).contains(&band_centre_hz(i)))
                .map(|i| self.bands[i])
                .collect();
            #[allow(clippy::cast_precision_loss)]
            (!inside.is_empty()).then(|| inside.iter().sum::<f32>() / inside.len() as f32)
        };
        let mud = mean_of(MUD_HZ.0, MUD_HZ.1)?;
        let under = mean_of(100.0, MUD_HZ.0)?;
        let over = mean_of(MUD_HZ.1, 1_000.0)?;
        let excess = mud - 0.5 * (under + over);
        if excess < MUD_DB || mud <= FLOOR_DB + 1.0 {
            return None;
        }
        let hottest = (0..BANDS)
            .filter(|&i| (MUD_HZ.0..MUD_HZ.1).contains(&band_centre_hz(i)))
            .max_by(|&a, &b| self.bands[a].total_cmp(&self.bands[b]).then(b.cmp(&a)))?;
        Some(Mud {
            hz: band_centre_hz(hottest).round(),
            excess_db: excess,
        })
    }

    /// ⛔⛔ **THE SIBILANCE, IF THERE IS ANY** — at least three sibilant windows and a hundredth of
    /// the playing ones; where it sits is the loudest 1/6-octave band of the sibilant windows'
    /// spectrum in [`SIBILANCE_HZ`], placed at its loudest bin.
    #[must_use]
    pub fn sibilance(&self) -> Option<Sibilance> {
        let windows = self.sibilant.iter().filter(|&&is| is).count();
        let playing = self.playing();
        #[allow(clippy::cast_precision_loss)]
        let share = windows as f32 / playing.max(1) as f32;
        if windows < 3 || share < 0.01 {
            return None;
        }
        let loudest = (0..BANDS)
            .filter(|&i| (SIBILANCE_HZ.0..=SIBILANCE_HZ.1).contains(&band_centre_hz(i)))
            .max_by(|&a, &b| {
                self.sibilant_bands[a]
                    .total_cmp(&self.sibilant_bands[b])
                    .then(b.cmp(&a))
            })?;
        let (lo, hi) = band_edges(loudest);
        let hz = self.peak_hz(&self.sibilant_spectrum, SIBILANCE_FFT, lo, hi)?;
        Some(Sibilance {
            hz,
            windows,
            share,
            level_db: power_mean_over(&self.top_levels, &self.sibilant),
        })
    }

    /// ⛔ **The stretch of `seconds` with the most of `score` in it**, in frames — the stretch a
    /// device is tried on, so a search over its threshold costs seconds, not the song. The
    /// earliest on a tie; the whole part when it is shorter.
    fn best_stretch(&self, seconds: f32, score: impl Fn(usize) -> f64) -> Range<usize> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let span = ((seconds * 1000.0 / WINDOW_MS).round() as usize).max(1);
        let windows = self.levels.len();
        if windows <= span {
            return 0..self.frames;
        }
        let mut running: f64 = (0..span).map(&score).sum();
        let (mut best, mut best_at) = (running, 0usize);
        for start in 1..=windows - span {
            running += score(start + span - 1) - score(start - 1);
            if running > best + 1e-9 {
                best = running;
                best_at = start;
            }
        }
        let from = best_at * self.window;
        from..((best_at + span) * self.window).min(self.frames)
    }

    /// ⛔ **The loudest stretch of `seconds`**, frames: the most power.
    #[must_use]
    pub fn loudest(&self, seconds: f32) -> Range<usize> {
        self.best_stretch(seconds, |at| 10f64.powf(f64::from(self.levels[at]) / 10.0))
    }

    /// ⛔ **The most sibilant stretch of `seconds`**, frames: the most sibilant windows, then
    /// the loudest of those.
    #[must_use]
    pub fn most_sibilant(&self, seconds: f32) -> Range<usize> {
        self.best_stretch(seconds, |at| {
            if self.sibilant[at] {
                1.0 + 10f64.powf(f64::from(self.levels[at]) / 10.0)
            } else {
                0.0
            }
        })
    }
}

/// ⛔ **How long `beats` beats last at `bpm`**, ms.
#[must_use]
pub fn beats_ms(bpm: f64, beats: f64) -> f64 {
    if bpm > 0.0 && bpm.is_finite() {
        60_000.0 / bpm * beats
    } else {
        500.0 * beats
    }
}

/// ⛔ **The feedback that lets an echo every `interval_ms` fall 60 dB in `fall_ms`**, percent:
/// `100 · 10^(−3 · interval / fall)`, at most 70 %.
#[must_use]
pub fn feedback_percent(interval_ms: f64, fall_ms: f64) -> f64 {
    if interval_ms <= 0.0 || fall_ms <= 0.0 {
        return 0.0;
    }
    (100.0 * 10f64.powf(-3.0 * interval_ms / fall_ms)).min(70.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;

    const RATE: f32 = 48_000.0;

    /// `seconds` of seeded white noise at `amplitude`, the same in both channels.
    fn noise(seconds: f32, amplitude: f32, seed: u64) -> Vec<f32> {
        let mut rng = Rng::new(seed);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = (seconds * RATE) as usize;
        (0..n).map(|_| amplitude * rng.next_bipolar()).collect()
    }

    fn sine(hz: f32, amplitude: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f32 / RATE;
                amplitude * (std::f32::consts::TAU * hz * t).sin()
            })
            .collect()
    }

    fn add(a: &[f32], b: &[f32]) -> Vec<f32> {
        a.iter().zip(b).map(|(x, y)| x + y).collect()
    }

    #[test]
    fn the_same_part_measures_the_same_bits_twice() {
        let part = add(&noise(3.0, 0.1, 7), &sine(2_500.0, 0.2, 3 * 48_000));
        let first = measure(&part, &part, RATE);
        let second = measure(&part, &part, RATE);
        assert_eq!(first, second);
        assert_eq!(first.resonance(), second.resonance());
    }

    #[test]
    fn a_planted_resonance_is_found_where_it_rings_and_noise_alone_has_none() {
        let flat = noise(4.0, 0.1, 3);
        assert_eq!(measure(&flat, &flat, RATE).resonance(), None);
        let ringing = add(&flat, &sine(2_500.0, 0.3, flat.len()));
        let found = measure(&ringing, &ringing, RATE)
            .resonance()
            .expect("the ring is a resonance");
        assert!((found.hz - 2_500.0).abs() < 10.0, "{found:?}");
        assert!(found.excess_db >= RESONANCE_DB, "{found:?}");
        assert!(found.persistence > 0.9, "{found:?}");
        assert!(found.cut_db() <= -3.0 && found.cut_db() >= -12.0);
    }

    #[test]
    fn a_melody_s_harmonics_are_not_a_resonance() {
        // ⚠ Eight notes a second apart, each a few harmonics: every band stands out of some frame,
        // none of most.
        let mut part = Vec::new();
        for (step, hz) in [220.0, 247.0, 277.0, 294.0, 330.0, 370.0, 415.0, 440.0]
            .into_iter()
            .enumerate()
        {
            let n = 24_000;
            let mut note = vec![0.0f32; n];
            for harmonic in 1..=4u8 {
                let h = f32::from(harmonic);
                note = add(&note, &sine(hz * h, 0.2 / h, n));
            }
            let floor = noise(0.5, 0.01, step as u64 + 1);
            part.extend(add(&note, &floor));
        }
        assert_eq!(measure(&part, &part, RATE).resonance(), None);
    }

    #[test]
    fn sibilance_is_found_in_its_band_and_a_vowel_has_none() {
        let n = 3 * 48_000;
        let vowel: Vec<f32> = add(&sine(220.0, 0.3, n), &sine(660.0, 0.1, n));
        assert_eq!(measure(&vowel, &vowel, RATE).sibilance(), None);
        // A burst of noise band-passed at 7 kHz for 60 ms every 300 ms, loud against the vowel.
        let band = Design::new(Shape::BandPass, 7_000.0, 3.0, 0.0, RATE);
        let mut state = State::default();
        let hiss: Vec<f32> = noise(3.0, 0.9, 11)
            .into_iter()
            .map(|x| state.run(&band, x))
            .collect();
        let mut voiced = vowel.clone();
        for (i, sample) in voiced.iter_mut().enumerate() {
            if i % 14_400 < 2_880 {
                *sample = 0.05 * *sample + hiss[i];
            }
        }
        let found = measure(&voiced, &voiced, RATE)
            .sibilance()
            .expect("the bursts are sibilant");
        assert!((found.hz - 7_000.0).abs() < 600.0, "{found:?}");
        assert!(found.share > 0.1, "{found:?}");
    }

    #[test]
    fn the_correlation_at_any_width_is_what_the_width_makes() {
        // ⛔ The closed form against the channels themselves: l = m + w·s, r = m − w·s.
        let m = add(&noise(1.0, 0.2, 5), &sine(300.0, 0.1, 48_000));
        let s: Vec<f32> = noise(1.0, 0.3, 6)
            .iter()
            .zip(&m)
            .map(|(x, y)| x + 0.4 * y)
            .collect();
        let left = add(&m, &s);
        let right: Vec<f32> = m.iter().zip(&s).map(|(a, b)| a - b).collect();
        let field = measure(&left, &right, RATE).stereo;
        for width in [0.0, 0.5, 1.0, 1.5] {
            #[allow(clippy::cast_possible_truncation)]
            let w = width as f32;
            let l: Vec<f32> = m.iter().zip(&s).map(|(a, b)| a + w * b).collect();
            let r: Vec<f32> = m.iter().zip(&s).map(|(a, b)| a - w * b).collect();
            let direct = crate::analysis::correlation(&l, &r);
            assert!(
                (field.correlation_at(width) - direct).abs() < 1e-3,
                "{width}: {} vs {direct}",
                field.correlation_at(width)
            );
        }
    }

    #[test]
    fn an_out_of_phase_side_gets_the_widest_width_that_is_mono_safe() {
        let m = noise(1.0, 0.1, 8);
        let s = noise(1.0, 0.3, 9);
        let left = add(&m, &s);
        let right: Vec<f32> = m.iter().zip(&s).map(|(a, b)| a - b).collect();
        let field = measure(&left, &right, RATE).stereo;
        assert!(field.correlation() < -0.5, "{}", field.correlation());
        let width = field
            .widest_safe(1.0, 0.2)
            .expect("a narrower width is safe");
        assert!(field.correlation_at(width) >= 0.2);
        assert!(field.correlation_at(width + 0.01) < 0.2);
        // Already safe: nothing to change.
        assert_eq!(field.widest_safe(width, 0.2), None);
    }

    #[test]
    fn the_floor_and_the_body_are_read_from_the_levels() {
        let mut part = noise(2.0, 0.001, 4);
        for (i, sample) in part.iter_mut().enumerate() {
            if (i / 24_000).is_multiple_of(2) {
                *sample += 0.3 * (std::f32::consts::TAU * 200.0 * i as f32 / RATE).sin();
            }
        }
        let measured = measure(&part, &part, RATE);
        let (floor, body) = measured.floor_and_body();
        assert!((-70.0..-55.0).contains(&floor), "{floor}");
        assert!((-15.0..-8.0).contains(&body), "{body}");
    }

    #[test]
    fn the_loudest_stretch_is_where_the_part_is_loudest() {
        let mut part = noise(6.0, 0.01, 2);
        for sample in &mut part[3 * 48_000..4 * 48_000] {
            *sample *= 30.0;
        }
        let measured = measure(&part, &part, RATE);
        let stretch = measured.loudest(1.0);
        assert!(stretch.start.abs_diff(3 * 48_000) <= 480, "{stretch:?}");
        assert_eq!(stretch.len(), 48_000);
    }

    #[test]
    fn a_parts_floor_is_under_where_its_sound_begins() {
        // A tone at 400 Hz over a hiss 30 dB down: the sound begins at 400, its floor is
        // half an octave under that band, and capped at 300 Hz.
        let n = 4 * 48_000;
        let part = add(&sine(400.0, 0.5, n), &noise(4.0, 0.002, 3));
        let measured = measure(&part, &part, RATE);
        let floor = measured.floor_hz();
        assert!((250.0..=FLOOR_MAX_HZ).contains(&floor), "{floor}");
        assert!(!measured.lives_low());
        // A 50 Hz tone: its weight is down there, and its floor is under it.
        let low = add(&sine(50.0, 0.5, n), &noise(4.0, 0.002, 4));
        let measured = measure(&low, &low, RATE);
        assert!(measured.lives_low());
        assert!(measured.floor_hz() < 40.0, "{}", measured.floor_hz());
    }

    #[test]
    fn a_parts_pulse_is_the_gap_between_its_onsets() {
        // A burst of hiss every 250 ms over near silence: a pulse of a quarter second.
        let hiss = noise(4.0, 0.3, 5);
        let part: Vec<f32> = hiss
            .iter()
            .enumerate()
            .map(|(i, x)| if (i % 12_000) < 3_000 { *x } else { 0.01 * *x })
            .collect();
        let gap = measure(&part, &part, RATE).onset_gap().expect("a pulse");
        assert!((gap - 0.25).abs() < 0.011, "{gap}");
        // A held tone has none.
        let held = sine(220.0, 0.3, 4 * 48_000);
        assert_eq!(measure(&held, &held, RATE).onset_gap(), None);
    }

    #[test]
    fn an_echo_falls_sixty_db_in_its_time() {
        let feedback = feedback_percent(250.0, 4_000.0);
        // 16 repeats to fall 60 dB: each 3.75 dB down.
        assert!((feedback - 100.0 * 10f64.powf(-3.0 / 16.0)).abs() < 1e-9);
        assert!((beats_ms(120.0, 1.0) - 500.0).abs() < 1e-9);
        assert!(feedback_percent(10.0, 10_000.0) <= 70.0);
    }
}
