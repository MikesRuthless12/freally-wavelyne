//! The master's car and phone checks (TASK-407, FR-182), and the monitor's "hear it as" speakers.
//!
//! **The checks** ([`phone`], [`car`]) run offline over a printed master (stereo, any length; they
//! allocate freely), on its spectra averaged over Hann-windowed [`FRAME`]-point frames half a frame
//! apart, read by the cards' own [`Spectrum`]. Each passes or names what to change
//! ([`CheckNote`]; the plugin words it and offers Apply). A silent master (under [`SILENCE_DB`])
//! passes both with neutral readings ([`PhoneCheck::default`], [`CarCheck::default`]).
//!
//! - **Phone**, what a phone's small speaker keeps:
//!   1. *the bass, heard through its harmonics*: the energy at 200–700 Hz against the energy at
//!      40–120 Hz, the bass's harmonics against its fundamentals (which a phone can't play). It
//!      fails when the fundamentals are strong (above −20 dB against the whole mix) and the
//!      harmonics sit more than 12 dB under them: [`CheckNote::AddBassHarmonics`];
//!   2. *the mono fold*: the channels' correlation above 0, and the mono sum `(L + R) / 2` no more
//!      than 6 dB under the channels' average power; else [`CheckNote::FixPhase`];
//!   3. *the low end mono*: the side's energy below 120 Hz at least 20 dB under the mid's, where
//!      there is a low end at all (within 40 dB of the whole mix); else
//!      [`CheckNote::NarrowLowEnd`].
//! - **Car**, what a cabin's low lift turns to boom: a straight line fitted by least squares
//!   through the averaged 1/6-octave bands ([`analysis::bands`]), dB over log-frequency, from
//!   50 Hz to 10 kHz, leaving out the two regions it measures (80–150 Hz and 200–400 Hz) so a
//!   build-up can't pull the line up toward itself and hide part of its own height. Each region's
//!   build-up is its bands' mean excess over the line; above +6 dB it fails:
//!   [`CheckNote::CutBoom`], [`CheckNote::CutLowMids`].
//!
//! Every threshold is a constant below, so the page can say the numbers it judged by.
//!
//! **The speakers** ([`PhoneSpeaker`], [`CarCabin`]) turn the monitor into one, and are never
//! printed. Each is a [`Processor`] with no settings, no bypass (the monitor takes it out of the
//! path instead) and no latency, built of [`crate::biquad`] sections:
//!
//! - *a phone*: the mono sum, a 4th-order Butterworth high-pass at 350 Hz, a +4 dB bell at
//!   1.75 kHz (Q 1) and a 2nd-order low-pass at 7 kHz, made up so pink noise keeps its level
//!   (equal power over 20 Hz–20 kHz, computed from the very sections it runs);
//! - *a car*: the stereo kept, a +6 dB low shelf at 70 Hz, a +2 dB bell at 120 Hz (Q 1) and a
//!   −2 dB high shelf at 8 kHz.

use std::f32::consts::FRAC_1_SQRT_2;

use crate::analysis::{self, Spectrum, BANDS};
use crate::biquad::{Design, Shape, State, Stereo};
use crate::util::FLOOR_DB;
use crate::Processor;

/// The checks' frame: 8192 points (171 ms, 5.9 Hz a bin, at 48 kHz), each half a frame on.
pub const FRAME: usize = 8192;
const HOP: usize = FRAME / 2;

/// A master whose channels' average power is under this (dBFS) is silence: nothing to check.
pub const SILENCE_DB: f32 = -100.0;
/// The whole mix, Hz.
pub const MIX_HZ: (f32, f32) = (20.0, 20_000.0);
/// The bass's fundamentals, Hz.
pub const BASS_FUNDAMENTALS_HZ: (f32, f32) = (40.0, 120.0);
/// The bass's harmonics a phone plays, Hz.
pub const BASS_HARMONICS_HZ: (f32, f32) = (200.0, 700.0);
/// The fundamentals are strong above this against the whole mix, dB.
pub const FUNDAMENTALS_STRONG_DB: f32 = -20.0;
/// The most the harmonics may sit under strong fundamentals, dB.
pub const HARMONICS_UNDER_MAX_DB: f32 = 12.0;
/// The most the mono sum may lose against the channels' average power, dB.
pub const MONO_LOSS_MAX_DB: f32 = 6.0;
/// The low end, Hz.
pub const LOW_END_HZ: (f32, f32) = (20.0, 120.0);
/// The most the side's low end may reach against the mid's, dB.
pub const LOW_END_SIDE_MAX_DB: f32 = -20.0;
/// A low end quieter than this against the whole mix has no width to check, dB.
pub const LOW_END_PRESENT_DB: f32 = -40.0;
/// The car's line is fitted over these, Hz.
pub const SLOPE_HZ: (f32, f32) = (50.0, 10_000.0);
/// The boom, Hz.
pub const BOOM_HZ: (f32, f32) = (80.0, 150.0);
/// The low mids, Hz.
pub const LOW_MIDS_HZ: (f32, f32) = (200.0, 400.0);
/// The most a region may stand over the line, dB.
pub const BUILDUP_MAX_DB: f32 = 6.0;
/// Bands centred above this share of the sample rate have no bins under them: left out.
const NYQUIST_SHARE: f32 = 0.45;

/// What a failed check suggests changing (the plugin words it and offers Apply).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub enum CheckNote {
    /// The bass lives in fundamentals a phone can't play: saturate it (or add its octave) so
    /// harmonics carry it.
    AddBassHarmonics,
    /// The mix cancels summed to mono: a part's polarity, or a widener, to fix.
    FixPhase,
    /// The low end is stereo: make it mono below 120 Hz.
    NarrowLowEnd,
    /// It booms at 80–150 Hz: cut there.
    CutBoom,
    /// It's muddy at 200–400 Hz: cut there.
    CutLowMids,
}

/// The phone check's verdict and readings.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct PhoneCheck {
    /// Whether the mix holds up on a phone: nothing in [`notes`](Self::notes).
    pub passed: bool,
    /// The bass's harmonics (200–700 Hz) against its fundamentals (40–120 Hz), dB.
    pub bass_through_harmonics_db: f32,
    /// The channels' correlation, −1 to +1.
    pub correlation: f32,
    /// How far the mono sum falls under the channels' average power, dB.
    pub mono_loss_db: f32,
    /// The side's energy below 120 Hz against the mid's, dB.
    pub low_end_side_db: f32,
    /// What to change, in the order found.
    pub notes: [Option<CheckNote>; 4],
}

impl Default for PhoneCheck {
    /// Nothing found: passed, the channels the same, no low end in the side.
    fn default() -> Self {
        Self {
            passed: true,
            bass_through_harmonics_db: 0.0,
            correlation: 1.0,
            mono_loss_db: 0.0,
            low_end_side_db: FLOOR_DB,
            notes: [None; 4],
        }
    }
}

/// The car check's verdict and readings.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct CarCheck {
    /// Whether the mix holds up in a car: nothing in [`notes`](Self::notes).
    pub passed: bool,
    /// The 80–150 Hz bands' mean excess over the mix's own slope, dB.
    pub buildup_80_150_db: f32,
    /// The 200–400 Hz bands' mean excess over the mix's own slope, dB.
    pub buildup_200_400_db: f32,
    /// What to change, in the order found.
    pub notes: [Option<CheckNote>; 4],
}

impl Default for CarCheck {
    /// Nothing found: passed, no build-up.
    fn default() -> Self {
        Self {
            passed: true,
            buildup_80_150_db: 0.0,
            buildup_200_400_db: 0.0,
            notes: [None; 4],
        }
    }
}

/// **Offline.** The phone check of a printed master at `sample_rate` (the samples both channels
/// have). [`Checker`] over the whole buffer at once.
pub fn phone(left: &[f32], right: &[f32], sample_rate: f32) -> PhoneCheck {
    let mut checker = Checker::new(sample_rate);
    checker.push(left, right);
    checker.finish().phone
}

/// **Offline.** The car check of a printed master at `sample_rate` (the samples both channels
/// have). [`Checker`] over the whole buffer at once.
pub fn car(left: &[f32], right: &[f32], sample_rate: f32) -> CarCheck {
    let mut checker = Checker::new(sample_rate);
    checker.push(left, right);
    checker.finish().car
}

/// Both checks of one master.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct Checks {
    /// As a phone's small speaker plays it.
    pub phone: PhoneCheck,
    /// As a car's cabin plays it.
    pub car: CarCheck,
}

/// **Offline, streamed** (Wavelyne's Phase M6, TASK-418): both checks of a master as it is
/// written, in pieces of any length — its spectra, its channels' correlation and its mean squares
/// summed as they go, so a master of any length is checked holding one frame of it, never the
/// whole. [`phone`] and [`car`] are this over one whole buffer: the same frames, the same sums,
/// in the same order, so the two give the same bits. ⚠ Allocates in `new` (a frame's window
/// and the spectra's sums); never on the audio thread.
#[derive(Clone, Debug)]
pub struct Checker {
    sample_rate: f32,
    spectrum: Spectrum,
    /// The last [`FRAME`] mid `(L + R) / 2` and side `(L − R) / 2` samples, twice over, so the
    /// newest frame is always one contiguous window: `[at..at + FRAME]`, oldest first.
    mid: Vec<f32>,
    side: Vec<f32>,
    at: usize,
    /// Samples pushed.
    count: usize,
    /// Each bin's power summed over the frames so far, the mid's and the side's.
    mid_power: Vec<f64>,
    side_power: Vec<f64>,
    frames: f64,
    /// The sums of squares, the mid's and the side's.
    mid_squares: f64,
    side_squares: f64,
    /// The channels' correlation's sums: `Σ l·r`, `Σ l²`, `Σ r²`.
    lr: f64,
    ll: f64,
    rr: f64,
}

impl Checker {
    /// A master at `sample_rate`, from its first sample.
    pub fn new(sample_rate: f32) -> Self {
        let spectrum = Spectrum::new(FRAME);
        let bins = spectrum.bins();
        Self {
            sample_rate,
            spectrum,
            mid: vec![0.0; 2 * FRAME],
            side: vec![0.0; 2 * FRAME],
            at: 0,
            count: 0,
            mid_power: vec![0.0; bins],
            side_power: vec![0.0; bins],
            frames: 0.0,
            mid_squares: 0.0,
            side_squares: 0.0,
            lr: 0.0,
            ll: 0.0,
            rr: 0.0,
        }
    }

    /// The next stretch of the master, any length (the samples both channels have). Every whole
    /// frame, half a frame on from the last, is analysed as it completes.
    pub fn push(&mut self, left: &[f32], right: &[f32]) {
        for (&l, &r) in left.iter().zip(right) {
            let (mid, side) = (0.5 * (l + r), 0.5 * (l - r));
            self.mid[self.at] = mid;
            self.mid[self.at + FRAME] = mid;
            self.side[self.at] = side;
            self.side[self.at + FRAME] = side;
            self.at = (self.at + 1) % FRAME;
            self.count += 1;
            self.mid_squares += f64::from(mid).powi(2);
            self.side_squares += f64::from(side).powi(2);
            let (l, r) = (f64::from(l), f64::from(r));
            self.lr += l * r;
            self.ll += l * l;
            self.rr += r * r;
            if self.count >= FRAME && (self.count - FRAME).is_multiple_of(HOP) {
                self.frame(FRAME);
            }
        }
    }

    /// The newest `len` samples analysed as one frame (zero-padded before them when `len` is
    /// under a frame) and added to the sums.
    fn frame(&mut self, len: usize) {
        let end = self.at + FRAME;
        add(
            &mut self.mid_power,
            self.spectrum.power(&self.mid[end - len..end]),
        );
        add(
            &mut self.side_power,
            self.spectrum.power(&self.side[end - len..end]),
        );
        self.frames += 1.0;
    }

    /// The mean of the squares summed in `sum` (0 for none).
    fn mean(&self, sum: f64) -> f64 {
        if self.count == 0 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let n = self.count as f64;
        sum / n
    }

    /// The channels' average power: the mean of `(l² + r²) / 2`, which is the mid's plus the
    /// side's.
    fn stereo_power(&self) -> f64 {
        self.mean(self.mid_squares) + self.mean(self.side_squares)
    }

    /// The channels' correlation, −1 to +1 (0 when either is silent) — `analysis::correlation`'s
    /// arithmetic over the sums.
    fn correlation(&self) -> f32 {
        let norm = (self.ll * self.rr).sqrt();
        if norm > 0.0 && norm.is_finite() {
            #[allow(clippy::cast_possible_truncation)]
            let c = (self.lr / norm).clamp(-1.0, 1.0) as f32;
            c
        } else {
            0.0
        }
    }

    /// Both checks of the whole master: a master shorter than a frame is the one frame it fills;
    /// a silent one passes both with neutral readings.
    pub fn finish(mut self) -> Checks {
        if analysis::power_db(self.stereo_power()) < SILENCE_DB {
            return Checks::default();
        }
        if self.count < FRAME {
            self.frame(self.count);
        }
        let spectra = self.spectra();
        Checks {
            phone: self.phone_of(&spectra),
            car: self.car_of(&spectra),
        }
    }

    /// The sums as dB a bin: the mid's, the side's, and the channels' average (their sum:
    /// `|M|² + |S|² = (|L|² + |R|²) / 2`, bin by bin).
    fn spectra(&self) -> Spectra {
        let frames = self.frames;
        let db = |power: &[f64]| -> Vec<f32> {
            power
                .iter()
                .map(|&p| analysis::power_db(p / frames))
                .collect()
        };
        Spectra {
            both: self
                .mid_power
                .iter()
                .zip(&self.side_power)
                .map(|(m, s)| analysis::power_db((m + s) / frames))
                .collect(),
            mid: db(&self.mid_power),
            side: db(&self.side_power),
        }
    }

    fn phone_of(&self, spectra: &Spectra) -> PhoneCheck {
        let sample_rate = self.sample_rate;
        let energy = |bins: &[f32], (lo, hi): (f32, f32)| {
            analysis::band_energy_db(bins, sample_rate, FRAME, lo, hi)
        };
        let mix = energy(&spectra.both, MIX_HZ);

        let fundamentals = energy(&spectra.both, BASS_FUNDAMENTALS_HZ);
        let bass_through_harmonics_db = energy(&spectra.both, BASS_HARMONICS_HZ) - fundamentals;
        let bass_lost = fundamentals - mix > FUNDAMENTALS_STRONG_DB
            && bass_through_harmonics_db < -HARMONICS_UNDER_MAX_DB;

        let correlation = self.correlation();
        let mono_loss_db = analysis::power_db(self.stereo_power())
            - analysis::power_db(self.mean(self.mid_squares));
        let folds_badly = correlation <= 0.0 || mono_loss_db > MONO_LOSS_MAX_DB;

        let low_end_side_db = energy(&spectra.side, LOW_END_HZ) - energy(&spectra.mid, LOW_END_HZ);
        let low_end_wide = energy(&spectra.both, LOW_END_HZ) - mix > LOW_END_PRESENT_DB
            && low_end_side_db > LOW_END_SIDE_MAX_DB;

        PhoneCheck {
            passed: !(bass_lost || folds_badly || low_end_wide),
            bass_through_harmonics_db,
            correlation,
            mono_loss_db,
            low_end_side_db,
            notes: notes(&[
                (bass_lost, CheckNote::AddBassHarmonics),
                (folds_badly, CheckNote::FixPhase),
                (low_end_wide, CheckNote::NarrowLowEnd),
            ]),
        }
    }

    fn car_of(&self, spectra: &Spectra) -> CarCheck {
        let sample_rate = self.sample_rate;
        let mut levels = [FLOOR_DB; BANDS];
        analysis::bands(&spectra.both, sample_rate, FRAME, &mut levels);
        // Each band as (its centre in Hz, in octaves, its level).
        let top = sample_rate * NYQUIST_SHARE;
        let points: Vec<(f32, f64, f64)> = levels
            .iter()
            .enumerate()
            .map(|(i, &db)| (analysis::band_centre_hz(i), db))
            .filter(|&(hz, _)| hz < top)
            .map(|(hz, db)| (hz, f64::from(hz).log2(), f64::from(db)))
            .collect();
        let inside = |hz: f32, (lo, hi): (f32, f32)| (lo..=hi).contains(&hz);
        let line = Line::fit(
            points
                .iter()
                .filter(|p| {
                    inside(p.0, SLOPE_HZ) && !inside(p.0, BOOM_HZ) && !inside(p.0, LOW_MIDS_HZ)
                })
                .map(|p| (p.1, p.2)),
        );
        let buildup = |region: (f32, f32)| {
            line.mean_excess(
                points
                    .iter()
                    .filter(|p| inside(p.0, region))
                    .map(|p| (p.1, p.2)),
            )
        };
        let buildup_80_150_db = buildup(BOOM_HZ);
        let buildup_200_400_db = buildup(LOW_MIDS_HZ);
        let boom = buildup_80_150_db > BUILDUP_MAX_DB;
        let mud = buildup_200_400_db > BUILDUP_MAX_DB;
        CarCheck {
            passed: !(boom || mud),
            buildup_80_150_db,
            buildup_200_400_db,
            notes: notes(&[(boom, CheckNote::CutBoom), (mud, CheckNote::CutLowMids)]),
        }
    }
}

/// The notes of the checks that failed, in order (the first four).
fn notes(found: &[(bool, CheckNote)]) -> [Option<CheckNote>; 4] {
    let mut notes = [None; 4];
    let failed = found
        .iter()
        .filter(|(failed, _)| *failed)
        .map(|&(_, note)| note);
    for (slot, note) in notes.iter_mut().zip(failed) {
        *slot = Some(note);
    }
    notes
}

/// A master's spectra averaged over its frames, dB a bin: the mid's, the side's, and the channels'
/// average.
struct Spectra {
    mid: Vec<f32>,
    side: Vec<f32>,
    both: Vec<f32>,
}

fn add(sum: &mut [f64], power: &[f64]) {
    for (s, &p) in sum.iter_mut().zip(power) {
        *s += p;
    }
}

/// A straight line through (octaves, dB) points, least squares.
#[derive(Clone, Copy, Debug)]
struct Line {
    intercept: f64,
    per_octave: f64,
}

impl Line {
    /// Flat through their mean when the points can't tell a slope (fewer than two places).
    fn fit(points: impl Iterator<Item = (f64, f64)>) -> Self {
        let (mut n, mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (x, y) in points {
            n += 1.0;
            sx += x;
            sy += y;
            sxx += x * x;
            sxy += x * y;
        }
        let spread = n * sxx - sx * sx;
        let per_octave = if spread > 1e-9 {
            (n * sxy - sx * sy) / spread
        } else {
            0.0
        };
        let intercept = if n > 0.0 {
            (sy - per_octave * sx) / n
        } else {
            0.0
        };
        Self {
            intercept,
            per_octave,
        }
    }

    /// The points' mean height over the line, dB (no points: 0).
    fn mean_excess(&self, points: impl Iterator<Item = (f64, f64)>) -> f32 {
        let (mut n, mut sum) = (0.0, 0.0);
        for (x, y) in points {
            n += 1.0;
            sum += y - (self.intercept + self.per_octave * x);
        }
        #[allow(clippy::cast_possible_truncation)]
        let excess = if n > 0.0 { (sum / n) as f32 } else { 0.0 };
        excess
    }
}

/// The phone speaker's high-pass corner, Hz (4th-order Butterworth).
const PHONE_HIGH_PASS_HZ: f32 = 350.0;
/// The 4th-order Butterworth's two sections' Qs: `1 / (2 sin((2k − 1)π / 8))`.
const BUTTERWORTH_4_Q: [f32; 2] = [1.306_563, 0.541_196_1];
/// The phone speaker's bump: Hz, Q, dB.
const PHONE_BUMP: (f32, f32, f32) = (1_750.0, 1.0, 4.0);
/// The phone speaker's low-pass corner, Hz (2nd-order Butterworth).
const PHONE_LOW_PASS_HZ: f32 = 7_000.0;

/// The monitor heard as a phone's speaker: mono, no bass, a forward middle. See the module's
/// docs; never printed.
#[derive(Clone, Debug)]
pub struct PhoneSpeaker {
    sections: [Design; 4],
    states: [State; 4],
    /// The gain that keeps pink noise at its level.
    makeup: f32,
}

impl PhoneSpeaker {
    /// At `sample_rate`. It holds no buffer, so any block length goes (`max_block` is the
    /// contract's).
    pub fn new(sample_rate: f32, _max_block: usize) -> Self {
        let sections = phone_sections(sample_rate);
        Self {
            sections,
            states: [State::default(); 4],
            makeup: pink_makeup(&sections, sample_rate),
        }
    }
}

impl Processor for PhoneSpeaker {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sections = phone_sections(sample_rate);
        self.makeup = pink_makeup(&self.sections, sample_rate);
        self.reset();
    }

    fn reset(&mut self) {
        for state in &mut self.states {
            state.reset();
        }
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let mut x = 0.5 * (*l + *r);
            for (state, design) in self.states.iter_mut().zip(&self.sections) {
                x = state.run(design, x);
            }
            x *= self.makeup;
            *l = x;
            *r = x;
        }
    }
}

pub(crate) fn phone_sections(sample_rate: f32) -> [Design; 4] {
    let [q1, q2] = BUTTERWORTH_4_Q;
    let (bump_hz, bump_q, bump_db) = PHONE_BUMP;
    [
        Design::new(Shape::HighPass, PHONE_HIGH_PASS_HZ, q1, 0.0, sample_rate),
        Design::new(Shape::HighPass, PHONE_HIGH_PASS_HZ, q2, 0.0, sample_rate),
        Design::new(Shape::Peak, bump_hz, bump_q, bump_db, sample_rate),
        Design::new(
            Shape::LowPass,
            PHONE_LOW_PASS_HZ,
            FRAC_1_SQRT_2,
            0.0,
            sample_rate,
        ),
    ]
}

/// The gain that gives pink noise its level back through `sections`: their power response's mean
/// over log-frequency (1/24-octave steps from 20 Hz to 20 kHz, or to just under Nyquist), inverted.
pub(crate) fn pink_makeup(sections: &[Design], sample_rate: f32) -> f32 {
    let top = 20_000f32.min(sample_rate * 0.49);
    let (mut sum, mut count) = (0.0f64, 0.0f64);
    for step in 0..=240u8 {
        let hz = 20.0 * 2f32.powf(f32::from(step) / 24.0);
        if hz > top {
            break;
        }
        let db: f32 = sections
            .iter()
            .map(|d| d.magnitude_db(hz, sample_rate))
            .sum();
        sum += 10f64.powf(f64::from(db) / 10.0);
        count += 1.0;
    }
    if sum > 0.0 {
        #[allow(clippy::cast_possible_truncation)]
        let gain = (count / sum).sqrt() as f32;
        gain
    } else {
        1.0
    }
}

/// The car cabin's low shelf: Hz, dB.
const CABIN_LOW_SHELF: (f32, f32) = (70.0, 6.0);
/// Its bump: Hz, Q, dB.
const CABIN_BUMP: (f32, f32, f32) = (120.0, 1.0, 2.0);
/// Its high shelf: Hz, dB.
const CABIN_HIGH_SHELF: (f32, f32) = (8_000.0, -2.0);

/// The monitor heard in a car: the cabin's low lift and its soft top. See the module's docs;
/// never printed.
#[derive(Clone, Debug)]
pub struct CarCabin {
    filters: [Stereo; 3],
}

impl CarCabin {
    /// At `sample_rate`. It holds no buffer, so any block length goes (`max_block` is the
    /// contract's).
    pub fn new(sample_rate: f32, _max_block: usize) -> Self {
        Self {
            filters: cabin_filters(sample_rate),
        }
    }
}

impl Processor for CarCabin {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.filters = cabin_filters(sample_rate);
    }

    fn reset(&mut self) {
        for filter in &mut self.filters {
            filter.reset();
        }
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            for filter in &mut self.filters {
                (*l, *r) = filter.run(*l, *r);
            }
        }
    }
}

fn cabin_filters(sample_rate: f32) -> [Stereo; 3] {
    cabin_sections(sample_rate).map(Stereo::new)
}

/// The car cabin's three sections at `sample_rate` — shared with the monitor's lens
/// (`crate::lens`), so *hear it as a car* is this cabin and no second one.
pub(crate) fn cabin_sections(sample_rate: f32) -> [Design; 3] {
    let (low_hz, low_db) = CABIN_LOW_SHELF;
    let (bump_hz, bump_q, bump_db) = CABIN_BUMP;
    let (high_hz, high_db) = CABIN_HIGH_SHELF;
    [
        Design::new(Shape::LowShelf, low_hz, FRAC_1_SQRT_2, low_db, sample_rate),
        Design::new(Shape::Peak, bump_hz, bump_q, bump_db, sample_rate),
        Design::new(
            Shape::HighShelf,
            high_hz,
            FRAC_1_SQRT_2,
            high_db,
            sample_rate,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;
    use std::f64::consts::TAU;

    const RATE: f32 = 48_000.0;

    /// `seconds` of a mix: a 50 Hz bass of its first `harmonics` (harmonic n at 0.5 / √n; one is
    /// the bare sine at 0.5) and a 1 kHz line at 0.1.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    #[allow(clippy::cast_sign_loss)]
    fn bass_mix(harmonics: u32, seconds: f32) -> Vec<f32> {
        let len = (RATE * seconds) as usize;
        (0..len)
            .map(|i| {
                let t = i as f64 / f64::from(RATE);
                let bass: f64 = (1..=harmonics)
                    .map(|n| {
                        let n = f64::from(n);
                        0.5 / n.sqrt() * (TAU * 50.0 * n * t).sin()
                    })
                    .sum();
                (bass + 0.1 * (TAU * 1000.0 * t).sin()) as f32
            })
            .collect()
    }

    /// Pink-ish noise: Paul Kellet's refined filter over the seeded white noise.
    fn pink(seed: u64, len: usize) -> Vec<f32> {
        let mut rng = Rng::new(seed);
        let mut b = [0.0f32; 7];
        (0..len)
            .map(|_| {
                let w = rng.next_bipolar();
                b[0] = 0.99886 * b[0] + w * 0.055_517_9;
                b[1] = 0.99332 * b[1] + w * 0.075_075_9;
                b[2] = 0.969 * b[2] + w * 0.153_852;
                b[3] = 0.8665 * b[3] + w * 0.310_485_6;
                b[4] = 0.55 * b[4] + w * 0.532_952_2;
                b[5] = -0.7616 * b[5] - w * 0.016_898;
                let pink = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + w * 0.5362;
                b[6] = w * 0.115_926;
                0.1 * pink
            })
            .collect()
    }

    /// `x` through an 8th-order Butterworth high-pass at `lo` and another low-pass at `hi`.
    fn band_passed(x: &[f32], lo: f32, hi: f32) -> Vec<f32> {
        #[allow(clippy::cast_precision_loss)]
        let qs =
            (1..=4).map(|k| 1.0 / (2.0 * ((2 * k - 1) as f32 * std::f32::consts::PI / 16.0).sin()));
        let mut sections: Vec<(Design, State)> = qs
            .clone()
            .map(|q| Design::new(Shape::HighPass, lo, q, 0.0, RATE))
            .chain(qs.map(|q| Design::new(Shape::LowPass, hi, q, 0.0, RATE)))
            .map(|d| (d, State::default()))
            .collect();
        x.iter()
            .map(|&s| {
                sections
                    .iter_mut()
                    .fold(s, |v, (design, state)| state.run(design, v))
            })
            .collect()
    }

    #[test]
    fn a_bass_of_its_bare_fundamental_fails_the_phone_and_passes_with_harmonics() {
        // The bare 50 Hz sine: nothing at 200–700 Hz but the window's leakage, ~90 dB down.
        let bare = bass_mix(1, 4.0);
        let check = phone(&bare, &bare, RATE);
        assert!(!check.passed);
        assert_eq!(
            check.notes,
            [Some(CheckNote::AddBassHarmonics), None, None, None]
        );
        assert!(check.bass_through_harmonics_db < -HARMONICS_UNDER_MAX_DB);
        // Harmonics up to 500 Hz: those at 200–700 Hz carry about 2 dB under the fundamentals'
        // band (50 and 100 Hz).
        let rich = bass_mix(10, 4.0);
        let check = phone(&rich, &rich, RATE);
        assert!(check.passed, "{check:?}");
        assert_eq!(check.notes, [None; 4]);
        assert!(check.bass_through_harmonics_db > -6.0, "{check:?}");
        assert!((check.correlation - 1.0).abs() < 1e-6);
        assert!(check.mono_loss_db.abs() < 1e-3);
    }

    #[test]
    fn one_channel_inverted_fails_the_mono_fold() {
        let left = bass_mix(10, 4.0);
        let right: Vec<f32> = left.iter().map(|x| -x).collect();
        let check = phone(&left, &right, RATE);
        assert!(check.correlation < 0.0);
        assert!(!check.passed);
        assert!(check.notes.contains(&Some(CheckNote::FixPhase)));
        assert!(check.mono_loss_db > MONO_LOSS_MAX_DB);
    }

    #[test]
    fn pink_noise_passes_the_car_and_a_boom_at_80_to_150_hz_fails_it() {
        let len = 8 * 48_000;
        let (left, right) = (pink(11, len), pink(12, len));
        let check = car(&left, &right, RATE);
        assert!(check.passed, "{check:?}");
        assert_eq!(check.notes, [None; 4]);
        assert!(check.buildup_80_150_db.abs() < 2.0 && check.buildup_200_400_db.abs() < 2.0);
        // +10 dB at 80–150 Hz: other pink noise, through a steep band-pass, added at nine times
        // the power. The filters' skirts lift the line a little: it reads about +7.8 dB.
        let boomy = |x: &[f32], seed: u64| -> Vec<f32> {
            let extra = band_passed(&pink(seed, len), 80.0, 150.0);
            x.iter().zip(extra).map(|(a, b)| a + 3.0 * b).collect()
        };
        let check = car(&boomy(&left, 21), &boomy(&right, 22), RATE);
        assert!(!check.passed);
        assert_eq!(check.notes, [Some(CheckNote::CutBoom), None, None, None]);
        assert!(check.buildup_80_150_db > BUILDUP_MAX_DB, "{check:?}");
    }

    #[test]
    fn silence_passes_and_any_length_is_checked() {
        assert_eq!(
            phone(&[0.0; 10_000], &[0.0; 10_000], RATE),
            PhoneCheck::default()
        );
        assert_eq!(car(&[], &[], RATE), CarCheck::default());
        // Shorter than a frame, the channels of different lengths.
        let (left, right) = (pink(1, 1000), pink(2, 900));
        let check = phone(&left, &right, RATE);
        assert!(check.correlation.is_finite() && check.mono_loss_db.is_finite());
        assert!(check.bass_through_harmonics_db.is_finite() && check.low_end_side_db.is_finite());
        let check = car(&left, &right, RATE);
        assert!(check.buildup_80_150_db.is_finite() && check.buildup_200_400_db.is_finite());
    }

    #[test]
    fn the_phone_speaker_sums_to_mono_and_drops_the_low_bass() {
        let mut speaker = PhoneSpeaker::new(RATE, 512);
        let mut left = pink(5, 48_000);
        let mut right: Vec<f32> = left.iter().map(|x| -x).collect();
        speaker.process(&mut left, &mut right);
        assert!(left.iter().chain(&right).all(|&y| y == 0.0));
        // 50 Hz: the 4th-order high-pass at 350 Hz takes about 65 dB off it (made up).
        speaker.reset();
        #[allow(clippy::cast_possible_truncation)]
        let sine: Vec<f32> = (0..48_000u32)
            .map(|i| (0.5 * (TAU * 50.0 * f64::from(i) / f64::from(RATE)).sin()) as f32)
            .collect();
        let (mut l, mut r) = (sine.clone(), sine.clone());
        speaker.process(&mut l, &mut r);
        let down = analysis::rms_db(&l[24_000..]) - analysis::rms_db(&sine[24_000..]);
        assert!(down <= -30.0, "{down}");
        speaker.process(&mut [], &mut []);
    }

    #[test]
    fn the_phone_speaker_keeps_pink_noise_near_its_level() {
        // Made up over 20 Hz–20 kHz; the noise also has some power below 20 Hz that the speaker
        // drops, so it comes out about 1.4 dB down.
        let mut speaker = PhoneSpeaker::new(RATE, 512);
        let x = pink(9, 4 * 48_000);
        let (mut l, mut r) = (x.clone(), x.clone());
        speaker.process(&mut l, &mut r);
        let change = analysis::rms_db(&l[48_000..]) - analysis::rms_db(&x[48_000..]);
        assert!(change.abs() < 3.0, "{change}");
        assert_eq!(l, r);
    }

    #[test]
    fn the_car_cabin_is_finite_and_stable() {
        let mut cabin = CarCabin::new(RATE, 512);
        let mut rng = Rng::new(17);
        let mut left: Vec<f32> = (0..48_000).map(|_| rng.next_bipolar()).collect();
        let mut right: Vec<f32> = (0..48_000)
            .map(|i| if i % 4_800 == 0 { 1.0 } else { 0.0 })
            .collect();
        cabin.process(&mut left, &mut right);
        assert!(left
            .iter()
            .chain(&right)
            .all(|y| y.is_finite() && y.abs() < 16.0));
        // A second and a half of silence after: it dies away to nothing.
        let (mut l, mut r) = (vec![0.0f32; 72_000], vec![0.0f32; 72_000]);
        cabin.process(&mut l, &mut r);
        assert!(l[48_000..]
            .iter()
            .chain(&r[48_000..])
            .all(|y| y.abs() < 1e-20));
        cabin.process(&mut [], &mut []);
    }

    /// ⛔ Wavelyne's Phase M6 (TASK-418): a master checked as it is written, in pieces of any
    /// length, gives exactly the checks of the whole buffer — a long one (many frames) and one
    /// shorter than a frame (the one frame it fills) alike.
    #[test]
    fn a_master_checked_in_pieces_is_checked_as_the_whole() {
        let bass = bass_mix(1, 3.3);
        let noise = pink(5, bass.len());
        let left: Vec<f32> = bass.iter().zip(&noise).map(|(b, n)| b + n).collect();
        let right: Vec<f32> = bass.iter().zip(&noise).map(|(b, n)| b - 0.5 * n).collect();
        for len in [left.len(), FRAME - 7] {
            let (left, right) = (&left[..len], &right[..len]);
            let mut checker = Checker::new(RATE);
            let mut at = 0;
            for piece in [1, 4_095, 4_096, 4_097, 333, 20_000].iter().cycle() {
                let end = (at + piece).min(len);
                checker.push(&left[at..end], &right[at..end]);
                at = end;
                if at == len {
                    break;
                }
            }
            let checks = checker.finish();
            assert_eq!(checks.phone, phone(left, right, RATE), "{len} samples");
            assert_eq!(checks.car, car(left, right, RATE), "{len} samples");
        }
        assert_eq!(
            Checker::new(RATE).finish(),
            Checks::default(),
            "nothing pushed is silence"
        );
    }
}
