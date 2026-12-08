//! ⛔⛔ **Wavelyne Wavetable's spectral oscillator** (TASK-666): a sound resynthesised from its
//! partials in real time, pitch and time apart, with its transients kept; spectral warps; and a
//! picture read as a spectrum.
//!
//! ## What it plays — four sources, one resynthesis
//!
//! Every [`HOP`](SpectralKind) a voice writes one frame of partials into a spectrum, inverse
//! transforms it (`crate::fft::Plan`, the one FFT, planned), windows it and overlap-adds it
//! (75 %), so pitch, time, and every warp act on the partials themselves:
//!
//! - **Sample** — the oscillator's own spectral slot (`oscN_spectral`), analysed once off the
//!   audio thread ([`Analysis`]: 2,048-point frames at 48 kHz, zero-phase Hann, hop 512, its
//!   pitch by the studio's YIN). A phase vocoder: each spectral peak's region of bins is moved to
//!   its new frequency **whole** (a 1999 phase-vocoder paper, the region kept, the peak's phase
//!   carried hop to hop and its neighbours locked to it — *Phase Lock*; off, every bin is its own
//!   partial). The note sets the pitch (against the sample's own); *Scan* sets the speed through
//!   it, 0 % frozen at the *Position*, synced to the tempo or free, held, looped or back and forth.
//! - **Image** — the patch's picture (`SPEC`, read by [`read_png`]): left to right is time, bottom
//!   to top the note's harmonics 1 to 128, brightness level; scanned as a sample is.
//! - **Table** — the oscillator's own wavetable at its position, its 512 harmonics taken each hop.
//! - **Harmonics** — a series made in code, the position morphing saw → square → triangle →
//!   sine; up to 1,024 partials. And what Sample and Image play when there is nothing in them.
//!
//! The three harmonic sources are written partial by partial as the exact transform of a
//! Blackman–Harris window ([`shape::Kernel`]), so a partial comes out a pure sinusoid to the
//! window's −92 dB; a sample's regions keep the analysis's own lobes.
//!
//! ## ⛔ D10 — the transients
//!
//! Found frame by frame by one broadband onset function at analysis ([`analysis`]); when a
//! voice's scan reaches a transient frame its phases are re-initialised from the analysis (phase
//! reset), so the attack comes back as the sample had it. ⛔ No peak is ever classed tonal or
//! transient, and there is one stream. ⛔ **No gain is moved on a transient frame** (2026-12-05,
//! the owner: no live patent): the *Transients* control, which did, is retired — Dolby's 2006
//! family claims a gain moved on events found in the audio (`docs/legal-review.md`). The reset
//! changes nothing of the sound but the smear it takes away.
//!
//! ## The warps, the filter, the band
//!
//! Two slots ([`Warp`]): Shift, Stretch and Harmonic Stretch move each partial; Formant Hold and
//! Formant Move move the envelope; Smear (in time), Blur (across), Enhance, Odd/Even, Partials,
//! Tilt, Random, Crush shape the levels; Phase Scatter the phases; Time Skew reads each partial
//! from its own moment; Vocode and Mask take another oscillator's spectrum (the slot's own warp
//! source, `oscN_warpM_source`).
//!
//! ⛔⛔ **Vocode is a classic channel vocoder** (the owner's choice of 2026-12-07,
//! `docs/legal/decisions-2026-12-07-m12.md` § 1): the other oscillator's level is taken in
//! [`CHANNELS`] overlapping quarter-octave channels, 80 Hz to 16 kHz, and each of this
//! oscillator's bins is MULTIPLIED by its channel's level (against the loudest channel), with one
//! fixed tilt. ⛔ It never divides by this oscillator's own envelope, never reads it at all —
//! dividing one sound's spectrum by its own envelope and multiplying by another's is what
//! Native Instruments' US 8,750,530 B2 claims (to 2032-06-28), and what Vocode did before. Then the band (Low Cut, High Cut) and the spectral filter
//! ([`Filter`]: shapes around a cutoff, a drawn mask from `SPEC`, or the table's own harmonics
//! as a mask), with its mix. Every gain is real and multiplies a partial's bins (D3).
//!
//! The oscillator's own two waveform warps act on the output where they can: the amplitude-stage
//! shapers and the two filter warps; the phase, rate and second-read warps belong to a table's
//! read and do nothing here.
//!
//! ## ⛔ The audio thread
//!
//! Everything is sized in [`OscKind::prepare`] (per voice: a ring of one frame, a 16-bit phase
//! per partial per unison copy, the smear's levels, two listening rings); a sample's analysis and
//! an image arrive built, by `Arc`, off the audio thread, and the one they replace is dropped
//! there. A frame's work runs at the voice's own hop, counted from its first sample, so a note
//! sounds the same at every host block size. A note's first sample needs the frames that overlap
//! it: three are made at once (the pre-roll) and the fourth's small share of the first hop given
//! back as a gain, so the attack is where it was in the sample.

pub mod analysis;
mod fastmath;
pub mod image;
pub mod shape;

#[cfg(test)]
mod tests;

pub use analysis::Analysis;
pub use image::{luminance, read_png, with_image, ImageError};
pub use shape::{Filter, Warp};

use std::sync::Arc;

use wavelyne_wavetable::osc::{OscFrame, OscKind, Ramp, Start};
use wavelyne_wavetable::params::kinds::spectral as fields;
use wavelyne_wavetable::state::{SpectralImage, IMAGE_ROWS, MASK_POINTS};
use wavelyne_wavetable::table::Wavetable;
use wavelyne_wavetable::warp::{self as waveform, Stage};
use wavelyne_wavetable::{params, MAX_UNISON};

use crate::complex::Complex;
use crate::fft::Plan;
use fastmath::{exp2, floor, fraction, log2, radians, sin_cos, turns};
use shape::{lagrange, shift_gains, Envelope, Kernel, REACH};

/// ⛔ A partial's index room: a sample's bins, or a harmonic source's partials.
pub const PARTIALS: usize = analysis::BINS;

/// The highest a partial is written, as a share of the rate (its lobe stays under Nyquist).
const NYQUIST_SHARE: f64 = 0.45;

/// ⛔ The pitch a harmonic source is "at" for its formants: middle C.
const REFERENCE_HZ: f64 = analysis::DEFAULT_ROOT_HZ;

/// ⛔ How long an image takes at 100 % with no tempo lock, in seconds.
pub const IMAGE_SECONDS: f64 = 4.0;

/// An image's level: a picture all white is 128 equal harmonics, scattered so they never peak
/// together — this holds it near a full-scale saw's loudness.
const IMAGE_LEVEL: f64 = 0.088;

/// A bin quieter than this, against nothing, is silence.
const SILENT: f64 = 1e-12;

/// The table's harmonics taken each hop (its top mip level keeps 512).
const TABLE_HARMONICS: usize = 512;

/// The table's frame, decimated, in points.
const TABLE_POINTS: usize = 2_048;

/// ⛔ The frame length at `rate`: about 43 ms at every rate, a power of two.
#[must_use]
pub fn size_for(rate: f64) -> usize {
    if rate > 132_000.0 {
        8_192
    } else if rate > 66_000.0 {
        4_096
    } else if rate < 33_000.0 {
        1_024
    } else {
        2_048
    }
}

/// ⛔ **The patch's image, as the kind reads it**: each column's harmonics' amplitudes, and a
/// phase for each harmonic that keeps them from peaking together.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageSource {
    /// How many columns.
    columns: usize,
    /// `columns × IMAGE_ROWS` amplitudes, column by column.
    levels: Vec<f32>,
    /// Each harmonic's phase, as a unit rotation.
    phases: Vec<(f64, f64)>,
}

impl ImageSource {
    /// ⛔ The picture's brightnesses as amplitudes: black is silence, white full, 60 dB between.
    /// Off the audio thread.
    #[must_use]
    pub fn new(image: &SpectralImage) -> Self {
        let mut levels = Vec::with_capacity(image.columns() * IMAGE_ROWS);
        for column in 0..image.columns() {
            for brightness in image.column(column) {
                let level = if *brightness == 0 {
                    0.0
                } else {
                    let below = (f64::from(*brightness) / 255.0 - 1.0) * 60.0;
                    10f64.powf(below / 20.0) * IMAGE_LEVEL
                };
                #[allow(clippy::cast_possible_truncation)]
                let narrowed = level as f32;
                levels.push(narrowed);
            }
        }
        // ⚠ The low-crest phase schedule: harmonic h at π·h²/N, the flattest a sum of equal partials gets.
        let phases = (1..=IMAGE_ROWS)
            .map(|h| {
                #[allow(clippy::cast_precision_loss)]
                let angle = core::f64::consts::PI * (h * h) as f64 / IMAGE_ROWS as f64;
                let (sin, cos) = angle.sin_cos();
                (cos, sin)
            })
            .collect();
        Self {
            columns: image.columns(),
            levels,
            phases,
        }
    }

    /// Column `column`'s row `row`'s amplitude.
    fn level(&self, column: usize, row: usize) -> f64 {
        self.levels
            .get(column * IMAGE_ROWS + row)
            .map_or(0.0, |level| f64::from(*level))
    }
}

/// ⛔ The controls, read at one hop.
#[derive(Clone, Copy, Debug)]
struct Settings {
    /// [`fields::SOURCES`].
    source: usize,
    /// The scan's speed, as a fraction (1: the source's own).
    scan: f64,
    /// [`fields::SYNCS`].
    sync: usize,
    /// [`fields::LOOPS`].
    looping: usize,
    /// Phase lock.
    lock: bool,
    /// The band's lower edge, hertz.
    low_cut: f64,
    /// Its upper edge.
    high_cut: f64,
    /// The spectral filter.
    filter: Filter,
    /// Where it sits, hertz.
    cutoff: f64,
    /// Its width, `0 ..= 1`.
    width: f64,
    /// Its mix, `0 ..= 1`.
    mix: f64,
    /// The two warp slots and their amounts, `−1 ..= 1`.
    warps: [(Warp, f64); 2],
    /// ⛔ Each slot's stretch exponent, worked out once a frame (a copy with no warp spread
    /// reads it rather than working it out per partial).
    powers: [f64; 2],
    /// Each slot's formant factor, once a frame.
    factors: [f64; 2],
}

impl Settings {
    /// Read `controls` (the block's fields) `at` samples into the tick.
    fn read(controls: &[Ramp; fields::FIELDS], at: usize) -> Self {
        let value = |field: usize| controls[field].at(at);
        let warps = [
            (
                Warp::from_value(value(fields::WARP1)),
                (value(fields::WARP1_AMOUNT) / 100.0).clamp(-1.0, 1.0),
            ),
            (
                Warp::from_value(value(fields::WARP2)),
                (value(fields::WARP2_AMOUNT) / 100.0).clamp(-1.0, 1.0),
            ),
        ];
        Self {
            source: shape::index(value(fields::SOURCE)),
            scan: value(fields::SCAN) / 100.0,
            sync: shape::index(value(fields::SYNC)),
            looping: shape::index(value(fields::LOOP)),
            lock: value(fields::PHASE_LOCK) >= 0.5,
            low_cut: value(fields::LOW_CUT),
            high_cut: value(fields::HIGH_CUT),
            filter: Filter::from_value(value(fields::FILTER)),
            cutoff: value(fields::CUTOFF).max(1.0),
            width: (value(fields::WIDTH) / 100.0).clamp(0.0, 1.0),
            mix: (value(fields::MIX) / 100.0).clamp(0.0, 1.0),
            warps,
            powers: warps.map(|(_, amount)| shape::stretch_power(amount)),
            factors: warps.map(|(_, amount)| shape::formant_factor(amount)),
        }
    }

    /// The first slot holding `warp`, its amount.
    fn amount(&self, warp: Warp) -> Option<f64> {
        self.warps
            .iter()
            .find(|(slot, _)| *slot == warp)
            .map(|(_, amount)| *amount)
    }

    /// Whether either slot holds `warp`.
    fn has(&self, warp: Warp) -> bool {
        self.warps.iter().any(|(slot, _)| *slot == warp)
    }

    /// The band's lower edge, `log2`, or `None` when it is open.
    fn low(&self) -> Option<f64> {
        (self.low_cut > 20.5).then(|| self.low_cut.log2())
    }

    /// The band's upper edge, `log2`, or `None` when it is open.
    fn high(&self) -> Option<f64> {
        (self.high_cut < 19_500.0).then(|| self.high_cut.log2())
    }

    /// ⛔ A partial at `f` hertz moved by the frequency warps, the copy's warp spread added.
    fn moved(&self, f: f64, f0: f64, spread: f64) -> f64 {
        let mut f = f;
        for (slot, (warp, amount)) in self.warps.into_iter().enumerate() {
            if !warp.moves_frequency() {
                continue;
            }
            let a = (amount + spread).clamp(-1.0, 1.0);
            if a == 0.0 {
                continue;
            }
            let power = if spread == 0.0 {
                self.powers[slot]
            } else {
                shape::stretch_power(a)
            };
            f = match warp {
                Warp::Shift => shape::shift(f, a),
                Warp::Stretch => shape::stretch_by(f, f0, power),
                Warp::HarmonicStretch => shape::harmonic_stretch_by(f, f0, power),
                _ => f,
            };
        }
        f
    }

    /// ⛔ The formant warps' gain for a partial from `source` hertz (in the source's own frame)
    /// now at `out` hertz.
    fn formant(&self, envelope: &Envelope, source: f64, out: f64) -> f64 {
        let mut gain = 1.0;
        let mut own = None;
        for (slot, (warp, _)) in self.warps.into_iter().enumerate() {
            let wanted = match warp {
                Warp::FormantHold => out / self.factors[slot],
                Warp::FormantMove => source / self.factors[slot],
                _ => continue,
            };
            let at_source = *own.get_or_insert_with(|| envelope.log2_at(source));
            gain *= exp2((envelope.log2_at(wanted) - at_source).clamp(-6.0, 4.0));
        }
        gain
    }
}

/// ⛔ Fold a scan's travel `u` (in fractions of the source) by the loop mode into `0 ..= 1`.
fn fold(u: f64, looping: usize) -> f64 {
    if !u.is_finite() {
        return 0.0;
    }
    match looping {
        0 => u.clamp(0.0, 1.0),
        2 => {
            let w = u - 2.0 * floor(0.5 * u);
            if w > 1.0 {
                2.0 - w
            } else {
                w
            }
        }
        _ => fraction(u),
    }
}

/// ⛔ The scan's speed, in fractions of a source `seconds` long a sample at `rate`. A source with
/// no time of its own (a table, the harmonic series: `seconds` 0) does not scan.
fn velocity(settings: &Settings, seconds: f64, tempo: f64, rate: f64) -> f64 {
    if seconds.is_nan() || seconds <= 0.0 {
        return 0.0;
    }
    let beats = fields::SYNC_BEATS
        .get(settings.sync)
        .copied()
        .unwrap_or(0.0);
    let span = if beats > 0.0 {
        beats * 60.0 / tempo.max(1.0)
    } else {
        seconds
    };
    if span > 0.0 && rate > 0.0 {
        settings.scan / (span * rate)
    } else {
        0.0
    }
}

/// A source peak and the bins it owns.
#[derive(Clone, Copy, Debug, Default)]
struct Peak {
    /// Its bin.
    bin: u16,
    /// Its lowest bin.
    low: u16,
    /// Its highest.
    high: u16,
    /// Its level gain, the warps that do not depend on the copy.
    gain: f64,
}

/// A partial of a harmonic source.
#[derive(Clone, Copy, Debug, Default)]
struct Partial {
    /// ⛔ Its place in a voice's phases and smear: its harmonic less one, the same every hop,
    /// so a partial that falls silent and returns keeps its own.
    index: u16,
    /// Its frequency, as a multiple of the note's.
    multiple: f64,
    /// Its amplitude, every shared warp applied.
    amplitude: f64,
    /// Its phase, as a unit rotation.
    unit: (f64, f64),
}

/// ⛔ One voice's state.
#[derive(Clone, Debug)]
struct Voice {
    /// The overlap-add ring, left: the next `size` samples out.
    left: Vec<f32>,
    /// And right.
    right: Vec<f32>,
    /// Where the next sample out is.
    read: usize,
    /// Samples until the next frame.
    until: usize,
    /// ⛔ Whether the next sample needs a pre-roll (a note's start).
    fresh: bool,
    /// Samples since the note's start, up to a hop: the first hop's level made whole.
    since: usize,
    /// The scan's travel since the note began, in fractions of the source.
    travel: f64,
    /// The scan's speed at the last frame, fractions a sample.
    speed: f64,
    /// The frame (of a sample) the last frame read, for the transients met.
    head: Option<f64>,
    /// ⛔ The transient frame met last (D10): each is met once a pass.
    met: Option<usize>,
    /// Frames still to restart their phases for it.
    resets_left: u8,
    /// ⛔ Each copy's phase of each partial, 16-bit turns: `MAX_UNISON × PARTIALS`.
    phases: Vec<u16>,
    /// Smear's levels, one a partial.
    smear: Vec<f32>,
    /// The two warp slots' listening rings, one frame each.
    listening: [Vec<f32>; 2],
    /// Where the next listened sample goes.
    listened: usize,
    /// The note's seed.
    seed: u64,
    /// ⛔ Each unison copy's own moment, in seconds (up to 20 ms by the oscillator's random
    /// phase): copies started together would sound as one, so each is heard a little apart.
    delays: [f64; MAX_UNISON],
    /// The fundamental's phase, in cycles — the waveform warps' place in the cycle.
    theta: f64,
    /// The waveform filter warps' state: per slot, left and right.
    filters: [[f64; 2]; 2],
    /// This tick's own controls.
    controls: [Ramp; fields::FIELDS],
    /// The tempo.
    tempo: f64,
}

impl Voice {
    /// A voice for frames of `size`.
    fn new(size: usize) -> Self {
        let mut controls = [Ramp::default(); fields::FIELDS];
        for (field, slot) in controls.iter_mut().enumerate() {
            let value = params::PARAMS
                .get(fields::index(0, field))
                .map_or(0.0, |param| param.default);
            *slot = Ramp::hold(value);
        }
        Self {
            left: vec![0.0; size],
            right: vec![0.0; size],
            read: 0,
            until: 0,
            fresh: true,
            since: 0,
            travel: 0.0,
            speed: 0.0,
            head: None,
            met: None,
            resets_left: 0,
            phases: vec![0; MAX_UNISON * PARTIALS],
            smear: vec![0.0; PARTIALS],
            listening: [vec![0.0; size], vec![0.0; size]],
            listened: 0,
            seed: 0,
            delays: [0.0; MAX_UNISON],
            theta: 0.0,
            filters: [[0.0; 2]; 2],
            controls,
            tempo: 120.0,
        }
    }
}

/// ⛔ **Vocode's channels**: overlapping quarter-octave bands, a classic channel vocoder's
/// filter bank, from [`CHANNEL_FLOOR_HZ`] up to 16 kHz.
pub const CHANNELS: usize = 32;
/// Vocode's lowest channel's centre, hertz.
const CHANNEL_FLOOR_HZ: f64 = 80.0;
/// The octaves between two channels' centres: 80 Hz to 16 kHz in [`CHANNELS`] − 1 steps.
const CHANNEL_OCTAVES: f64 = 7.643_856_189_774_724 / (CHANNELS - 1) as f64;
/// ⛔ **Vocode's fixed tilt**: +6 dB an octave about 1 kHz, held at ±12 dB (250 Hz and 4 kHz).
/// ⚠ Fixed, never read from this oscillator: it brings a saw's or a square's own fall back level
/// between those two, so a vowel's formants come through as they did when Vocode flattened the
/// oscillator by its own envelope (measured, `docs/legal/decisions-2026-12-07-m12.md` § 1).
const TILT_PIVOT_HZ: f64 = 1_000.0;
/// How far the tilt reaches each way, octaves.
const TILT_REACH: f64 = 2.0;

/// ⛔ The work buffers, shared by every voice in turn.
#[derive(Clone, Debug)]
struct Scratch {
    /// The source frame's levels, one a partial.
    magnitude: Vec<f64>,
    /// Their frequencies, hertz.
    frequency: Vec<f64>,
    /// Their phases, radians.
    phase: Vec<f64>,
    /// Their phases as unit rotations.
    unit: Vec<(f64, f64)>,
    /// Blur's running sums.
    sums: Vec<f64>,
    /// The peaks.
    peaks: Vec<Peak>,
    /// A harmonic source's partials.
    partials: Vec<Partial>,
    /// The frame's left half-spectrum.
    left: Vec<Complex>,
    /// Its right.
    right: Vec<Complex>,
    /// The two packed for one inverse transform.
    packed: Vec<Complex>,
    /// ⛔ The gain at each output bin: the band, the filter, a vocoder, a mask.
    gains: Vec<f64>,
    /// The listening rings' spectra, both in one transform.
    heard: Vec<Complex>,
    /// Each slot's heard levels, one a bin.
    heard_levels: [Vec<f64>; 2],
    /// The source's envelope.
    envelope: Envelope,
    /// The table's frame, decimated, transformed.
    table: Vec<Complex>,
    /// The table's harmonics' amplitudes.
    table_amplitude: Vec<f64>,
    /// And phases.
    table_unit: Vec<(f64, f64)>,
    /// The table's first harmonics as a mask.
    table_mask: [f32; MASK_POINTS],
}

impl Scratch {
    fn new(size: usize) -> Self {
        let half = size / 2 + 1;
        Self {
            magnitude: vec![0.0; PARTIALS],
            frequency: vec![0.0; PARTIALS],
            phase: vec![0.0; PARTIALS],
            unit: vec![(1.0, 0.0); PARTIALS],
            sums: vec![0.0; PARTIALS + 1],
            peaks: Vec::with_capacity(PARTIALS),
            partials: Vec::with_capacity(PARTIALS),
            left: vec![Complex::ZERO; half],
            right: vec![Complex::ZERO; half],
            packed: vec![Complex::ZERO; size],
            gains: vec![1.0; half],
            heard: vec![Complex::ZERO; size],
            heard_levels: [vec![0.0; half], vec![0.0; half]],
            envelope: Envelope::default(),
            table: vec![Complex::ZERO; TABLE_POINTS],
            table_amplitude: vec![0.0; TABLE_HARMONICS + 1],
            table_unit: vec![(1.0, 0.0); TABLE_HARMONICS + 1],
            table_mask: [1.0; MASK_POINTS],
        }
    }
}

/// Which source a frame reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Sample,
    Image,
    Table,
    Harmonics,
}

/// ⛔⛔ **The spectral kind**, for every voice of one oscillator.
pub struct SpectralKind {
    /// The sample rate.
    rate: f64,
    /// The frame, in points.
    size: usize,
    /// The hop: a quarter frame.
    hop: usize,
    /// The frame's transform.
    plan: Plan,
    /// The table's transform.
    table_plan: Plan,
    /// A partial's lobe.
    kernel: Kernel,
    /// What a sample's frame is windowed by on the way out (its analysis window already in it).
    post_region: Vec<f64>,
    /// What a harmonic source's frame is windowed by (the lobe's window divided back out).
    post_kernel: Vec<f64>,
    /// The listening rings' window.
    window: Vec<f64>,
    /// ⛔ The first hop's gain: the pre-roll makes three of the four frames that overlap a
    /// note's first samples, and this gives back the fourth's share (its window's last quarter).
    start_gain: Vec<f64>,
    /// `log2` of each output bin's frequency.
    log2_bins: Vec<f64>,
    /// Every voice.
    voices: Vec<Voice>,
    /// The work buffers.
    scratch: Scratch,
    /// ⛔ The sample in the oscillator's spectral slot, analysed.
    sample: Option<Arc<Analysis>>,
    /// ⛔ The patch's image.
    image: Option<Arc<ImageSource>>,
    /// The oscillator's drawn mask, `0 ..= 1` a point.
    drawn: Option<[f32; MASK_POINTS]>,
}

impl Default for SpectralKind {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for SpectralKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpectralKind")
            .field("rate", &self.rate)
            .field("size", &self.size)
            .field("voices", &self.voices.len())
            .field("sample", &self.sample.is_some())
            .field("image", &self.image.is_some())
            .finish_non_exhaustive()
    }
}

impl SpectralKind {
    /// ⛔ A kind with nothing loaded, sized for one voice at 48 kHz until `prepare`. Off the
    /// audio thread.
    #[must_use]
    pub fn new() -> Self {
        let mut kind = Self {
            rate: 48_000.0,
            size: 0,
            hop: 0,
            plan: Plan::new(2),
            table_plan: Plan::new(TABLE_POINTS),
            kernel: Kernel::new(2),
            post_region: Vec::new(),
            post_kernel: Vec::new(),
            window: Vec::new(),
            start_gain: Vec::new(),
            log2_bins: Vec::new(),
            voices: Vec::new(),
            scratch: Scratch::new(2),
            sample: None,
            image: None,
            drawn: None,
        };
        kind.prepare(48_000.0, 1);
        kind
    }

    /// ⛔ **The sample to play**, analysed; the one it replaces comes back, to be dropped off
    /// the audio thread.
    pub fn set_sample(&mut self, sample: Option<Arc<Analysis>>) -> Option<Arc<Analysis>> {
        std::mem::replace(&mut self.sample, sample)
    }

    /// ⛔ **The patch's image**; the one it replaces comes back.
    pub fn set_image(&mut self, image: Option<Arc<ImageSource>>) -> Option<Arc<ImageSource>> {
        std::mem::replace(&mut self.image, image)
    }

    /// ⛔ **The oscillator's drawn mask**, `0 ..= 255` a point (none: the Drawn Mask filter
    /// passes everything).
    pub fn set_mask(&mut self, mask: Option<[u8; MASK_POINTS]>) {
        self.drawn = mask.map(|points| points.map(|point| f32::from(point) / 255.0));
    }

    /// The sample in its slot, analysed.
    #[must_use]
    pub fn sample(&self) -> Option<&Arc<Analysis>> {
        self.sample.as_ref()
    }

    /// The frame length now, in points.
    #[must_use]
    pub const fn size(&self) -> usize {
        self.size
    }

    /// ⛔ Pre-roll: the four frames that overlap a note's first sample, at once.
    fn preroll(&mut self, voice: usize, frame: &OscFrame<'_>, at: usize) {
        let hop = self.hop;
        let Some(state) = self.voices.get_mut(voice) else {
            return;
        };
        state.left.fill(0.0);
        state.right.fill(0.0);
        state.listening[0].fill(0.0);
        state.listening[1].fill(0.0);
        state.read = 0;
        state.listened = 0;
        state.travel = 0.0;
        state.head = None;
        state.theta = 0.0;
        state.filters = [[0.0; 2]; 2];
        state.fresh = false;
        state.since = 0;
        #[allow(clippy::cast_possible_wrap)]
        let hop_signed = hop as isize;
        // ⚠ Three frames, not four: the earliest's share of the first hop is its window's last
        // quarter, given back by `start_gain` instead of a whole frame's work at a note's start.
        for back in (0..3).rev() {
            self.frame(voice, frame, at, -back * hop_signed, back == 2);
        }
        if let Some(state) = self.voices.get_mut(voice) {
            state.until = hop;
        }
    }

    /// ⛔⛔ **One frame**, starting `start` samples from now (0, or before now in the pre-roll),
    /// its values read `at` samples into the tick. `reset`: the note's first frame.
    #[allow(clippy::too_many_lines)]
    fn frame(&mut self, voice: usize, frame: &OscFrame<'_>, at: usize, start: isize, reset: bool) {
        let rate = self.rate;
        let size = self.size;
        let hop = self.hop;
        let half = size / 2;
        let Self {
            plan,
            table_plan,
            kernel,
            post_region,
            post_kernel,
            window,
            log2_bins,
            voices,
            scratch,
            sample,
            image,
            drawn,
            ..
        } = self;
        let Some(state) = voices.get_mut(voice) else {
            return;
        };
        let settings = Settings::read(&state.controls, at);
        let note = frame.increment.at(at) * rate;
        let position = frame.position.at(at).clamp(0.0, 1.0);
        let layout = frame.unison;
        let copies = layout.copies.clamp(1, MAX_UNISON);
        let out_bin_hz = rate / size as f64;
        let limit = NYQUIST_SHARE * rate;
        let hop_seconds = hop as f64 / rate;
        #[allow(clippy::cast_precision_loss)]
        let ahead = start as f64 + half as f64;

        let source = match settings.source {
            fields::SOURCE_SAMPLE if sample.is_some() => Source::Sample,
            fields::SOURCE_IMAGE if image.is_some() => Source::Image,
            fields::SOURCE_TABLE if frame.table.is_some() => Source::Table,
            _ => Source::Harmonics,
        };
        let listening = settings.warps.iter().any(|(warp, _)| warp.listens());
        let formants = settings.has(Warp::FormantHold) || settings.has(Warp::FormantMove);
        let enhance = settings.amount(Warp::Enhance);
        let wants_envelope = formants || enhance.is_some();
        let wants_table = source == Source::Table || settings.filter == Filter::TableMask;

        for bin in &mut scratch.left[..=half] {
            *bin = Complex::ZERO;
        }
        for bin in &mut scratch.right[..=half] {
            *bin = Complex::ZERO;
        }

        // ── What the slots listen to ─────────────────────────────────────────────────────
        if listening {
            let mask = size - 1;
            for (n, slot) in scratch.heard.iter_mut().enumerate() {
                let ring = (state.listened + n) & mask;
                let w = window[n];
                *slot = Complex::new(
                    f64::from(state.listening[0][ring]) * w,
                    f64::from(state.listening[1][ring]) * w,
                );
            }
            plan.forward(&mut scratch.heard);
            let scale = 4.0 / size as f64;
            for k in 0..=half {
                let z = scratch.heard[k];
                let mirror = scratch.heard[(size - k) & mask];
                // Two real signals out of one transform: X₀ = (Z + Z̄ₙ₋ₖ)/2, X₁ = (Z − Z̄ₙ₋ₖ)/2i.
                let first = Complex::new(0.5 * (z.re + mirror.re), 0.5 * (z.im - mirror.im));
                let second = Complex::new(0.5 * (z.im + mirror.im), -0.5 * (z.re - mirror.re));
                for (slot, value) in [first, second].into_iter().enumerate() {
                    let level = (value.re * value.re + value.im * value.im).sqrt() * scale;
                    scratch.heard_levels[slot][k] = level;
                }
            }
        }

        // ── The table, when it is the source or the mask ────────────────────────────────
        if wants_table {
            table_harmonics(frame.table, position, table_plan, scratch);
        }

        // ── The source, and its root ─────────────────────────────────────────────────────
        let mut reset_frame = reset;
        let root = match source {
            Source::Sample => sample.as_ref().map_or(REFERENCE_HZ, |a| a.root_hz()),
            _ => REFERENCE_HZ,
        };

        // The kernel path's partials, or the sample's peaks, for the scan point `u`.
        let seconds = match source {
            Source::Sample => sample.as_ref().map_or(0.0, |a| a.seconds()),
            Source::Image => IMAGE_SECONDS,
            _ => 0.0,
        };
        let speed = velocity(&settings, seconds, state.tempo, rate);
        state.speed = speed;
        // ⛔ Where the scan stands now, and how far this frame's centre is from it. ⚠ A pre-roll
        // frame centred before the note's start reads before the start (a sample's first frame,
        // the window that only just reaches it) — never a wrap to the end.
        let base = position + state.travel;
        let lead = speed * ahead;
        let before = start < 0 && lead < 0.0;
        let scan = |offset: f64| -> f64 {
            if before {
                fold(base + offset, settings.looping) + lead
            } else {
                fold(base + offset + lead, settings.looping)
            }
        };
        let spread_positions = copies > 1
            && layout.position[..copies]
                .iter()
                .any(|offset| *offset != layout.position[0]);

        // The output-bin gains: the band, the filter, the listening warps.
        let low = settings.low();
        let high = settings.high();
        let gains_on =
            low.is_some() || high.is_some() || settings.filter != Filter::Off || listening;

        let mut first_build = true;
        let mut built_for = f64::NAN;
        for copy in 0..copies {
            let offset = if spread_positions {
                layout.position[copy]
            } else {
                0.0
            };
            if first_build || (spread_positions && offset != built_for) {
                built_for = offset;
                let point = scan(offset);
                match source {
                    Source::Sample => {
                        if let Some(analysis) = sample.as_deref() {
                            let span = analysis.last() - analysis.first();
                            let head = analysis.first() + point * span;
                            if first_build {
                                // ⛔ D10: a transient frame coming up in the scan, whole frames.
                                if transient(analysis, state, head, reset) {
                                    reset_frame = true;
                                }
                            }
                            read_sample(analysis, head, settings.amount(Warp::TimeSkew), scratch);
                        }
                        shape_bins(
                            &settings,
                            state,
                            first_build,
                            reset_frame,
                            hop,
                            rate,
                            root,
                            wants_envelope,
                            enhance,
                            scratch,
                        );
                    }
                    Source::Image => {
                        if let Some(picture) = image.as_deref() {
                            image_partials(picture, point, note, layout, limit, scratch);
                        }
                        shape_partials(
                            &settings,
                            state,
                            first_build,
                            reset,
                            hop,
                            rate,
                            wants_envelope,
                            enhance,
                            scratch,
                        );
                    }
                    Source::Table => {
                        table_partials(note, layout, limit, scratch);
                        shape_partials(
                            &settings,
                            state,
                            first_build,
                            reset,
                            hop,
                            rate,
                            wants_envelope,
                            enhance,
                            scratch,
                        );
                    }
                    Source::Harmonics => {
                        let morph = (position + offset).clamp(0.0, 1.0);
                        harmonic_partials(morph, note, layout, limit, scratch);
                        shape_partials(
                            &settings,
                            state,
                            first_build,
                            reset,
                            hop,
                            rate,
                            wants_envelope,
                            enhance,
                            scratch,
                        );
                    }
                }
                if first_build && gains_on {
                    output_gains(&settings, low, high, drawn.as_ref(), log2_bins, scratch);
                }
                first_build = false;
            }

            // ── This copy's partials into the frame ─────────────────────────────────────────
            let f0 = note * layout.ratio[copy];
            if !(f0 > 0.0 && f0.is_finite()) {
                continue;
            }
            let pans = (layout.left[copy], layout.right[copy]);
            let spread = layout.warp[copy];
            let phases = &mut state.phases[copy * PARTIALS..(copy + 1) * PARTIALS];
            let place = Place {
                f0,
                spread,
                pans,
                out_bin_hz,
                limit,
                hop_seconds,
                gains_on,
                formants,
                reset: reset_frame,
                seed: state.seed ^ (copy as u64).wrapping_mul(0x2545_F491_4F6C_DD1D),
                delay: state.delays[copy],
            };
            if source == Source::Sample {
                let ratio = f0 / root.max(1e-9);
                write_regions(&settings, &place, ratio, phases, scratch);
            } else {
                write_partials(&settings, &place, kernel, phases, scratch);
            }
        }

        // ── Back to time, windowed, into the ring ───────────────────────────────────────────
        let packed = &mut scratch.packed;
        let (left, right) = (&scratch.left, &scratch.right);
        packed[0] = Complex::new(left[0].re, right[0].re);
        packed[half] = Complex::new(left[half].re, right[half].re);
        for k in 1..half {
            let (l, r) = (left[k], right[k]);
            packed[k] = Complex::new(l.re - r.im, l.im + r.re);
            packed[size - k] = Complex::new(l.re + r.im, r.re - l.im);
        }
        plan.inverse(packed);
        let post = if source == Source::Sample {
            &post_region[..]
        } else {
            &post_kernel[..]
        };
        let mask = size - 1;
        for n in 0..size {
            #[allow(clippy::cast_possible_wrap)]
            let t = start + n as isize;
            if t < 0 {
                continue;
            }
            #[allow(clippy::cast_sign_loss)]
            let ring = (state.read + t as usize) & mask;
            let value = packed[(n + half) & mask];
            let w = post[n];
            let (l, r) = (value.re * w, value.im * w);
            // ⚠ Non-finite is nothing; and nothing that small is kept, so a fading partial never
            // leaves a denormal in the ring.
            if l.is_finite() && r.is_finite() && (l.abs() > 1e-30 || r.abs() > 1e-30) {
                #[allow(clippy::cast_possible_truncation)]
                let (l, r) = (l as f32, r as f32);
                state.left[ring] += l;
                state.right[ring] += r;
            }
        }
    }
}

/// ⛔⛔ **D10 at playback: whether this frame restarts its phases for a transient.**
///
/// A transient frame of the analysis is met when the scan, moving, comes within the frames whose
/// windows hold it — two frames ahead in the scan's direction, one behind. From then the next
/// four frames (one window's worth of hops) restart every bin's phase from the analysis: the
/// frames that overlap the attack all carry its own phases, so it comes back where and as sharp
/// as it was. ⚠ Each transient once a pass (a frozen or a slow scan does not restart it hop after
/// hop); a scan that has moved four frames away may meet it again. ⛔ The whole frame, every bin
/// alike: no peak is ever told tonal or transient.
fn transient(analysis: &Analysis, state: &mut Voice, head: f64, start: bool) -> bool {
    let previous = state.head.replace(head);
    if start {
        state.met = None;
        state.resets_left = 0;
    }
    let nearest = |x: f64| -> i64 {
        #[allow(clippy::cast_possible_truncation)]
        let whole = floor(x + 0.5) as i64;
        whole
    };
    let here = nearest(head);
    if let Some(met) = state.met {
        #[allow(clippy::cast_possible_wrap)]
        if (here - met as i64).abs() > 4 {
            state.met = None;
        }
    }
    let moving = previous.map_or(start, |previous| (head - previous).abs() > 0.05);
    if moving {
        let forward = previous.is_none_or(|previous| head >= previous);
        let (from, to) = if forward {
            (here - 1, here + 2)
        } else {
            (here - 2, here + 1)
        };
        let coming = (from..=to)
            .filter_map(|frame| usize::try_from(frame).ok())
            .map(|frame| (frame, analysis.transient(frame)))
            .filter(|(_, strength)| *strength > 0.0)
            .fold(None, |best: Option<(usize, f32)>, now| match best {
                Some(best) if best.1 >= now.1 => Some(best),
                _ => Some(now),
            });
        if let Some((frame, _)) = coming {
            if state.met != Some(frame) {
                state.met = Some(frame);
                state.resets_left = 4;
            }
        }
    }
    if state.resets_left > 0 {
        state.resets_left -= 1;
        true
    } else {
        false
    }
}

/// ⛔ A sample's frame at `head` (frames, fractional) into the scratch: each bin's level read
/// between the two frames, its frequency and phase from the nearer. With Time Skew each bin reads
/// its own moment: the head moved by the skew in proportion to its frequency, up to a quarter of
/// the sample either way.
fn read_sample(analysis: &Analysis, head: f64, skew: Option<f64>, scratch: &mut Scratch) {
    let span = analysis.last() - analysis.first();
    let silent: [analysis::Bin; 0] = [];
    // The two frames either side of `at`, and how far between.
    let frames = |at: f64| -> (&[analysis::Bin], &[analysis::Bin], f64) {
        if at.is_nan() || at < 0.0 {
            return (&silent, &silent, 0.0);
        }
        let whole = floor(at);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let first = whole as usize;
        (analysis.frame(first), analysis.frame(first + 1), at - whole)
    };
    let read = |a: &[analysis::Bin], b: &[analysis::Bin], mix: f64, k: usize| {
        let a = a.get(k).copied().unwrap_or_default();
        let b = b.get(k).copied().unwrap_or_default();
        let near = if mix < 0.5 { a } else { b };
        let level =
            (f64::from(b.magnitude) - f64::from(a.magnitude)) * mix + f64::from(a.magnitude);
        (level, near.frequency(k), radians(near.phase))
    };
    let (a, b, mix) = frames(head);
    for k in 0..PARTIALS {
        let (level, frequency, phase) = match skew {
            Some(amount) => {
                #[allow(clippy::cast_precision_loss)]
                let along = k as f64 / PARTIALS as f64 - 0.5;
                let at = (head + 0.5 * amount * along * span).clamp(0.0, analysis.last());
                let (a, b, mix) = frames(at);
                read(a, b, mix, k)
            }
            None => read(a, b, mix, k),
        };
        scratch.magnitude[k] = level;
        scratch.frequency[k] = frequency;
        scratch.phase[k] = phase;
    }
}

/// ⛔ The level warps on a sample's bins, its peaks and their regions, each peak's shared gain.
#[allow(clippy::too_many_arguments)]
fn shape_bins(
    settings: &Settings,
    state: &mut Voice,
    first: bool,
    reset: bool,
    hop: usize,
    rate: f64,
    root: f64,
    wants_envelope: bool,
    enhance: Option<f64>,
    scratch: &mut Scratch,
) {
    let magnitude = &mut scratch.magnitude;
    // Smear: each bin's level carried on through time (the first build of a hop moves it on;
    // a spread copy's own scan point reads its levels as they are).
    if let Some(amount) = settings.amount(Warp::Smear) {
        if first {
            let c = shape::smear_coefficient(amount, hop, rate);
            for (level, held) in magnitude.iter_mut().zip(state.smear.iter_mut()) {
                let next = if reset {
                    *level
                } else {
                    f64::from(*held) * c + *level * (1.0 - c)
                };
                #[allow(clippy::cast_possible_truncation)]
                {
                    *held = if next > 1e-20 { next as f32 } else { 0.0 };
                }
                *level = next;
            }
        }
    }
    // Blur: each bin's level spread over its neighbours.
    if let Some(amount) = settings.amount(Warp::Blur) {
        blur(magnitude, &mut scratch.sums, shape::blur_reach(amount));
    }
    let peak = magnitude.iter().fold(0.0_f64, |a, b| a.max(*b));
    if let Some(amount) = settings.amount(Warp::Crush) {
        for level in magnitude.iter_mut() {
            *level = shape::crush(*level, peak, amount);
        }
    }
    // ⚠ 90 dB under the frame's loudest bin is silence: nothing there is written.
    let floor_level = (peak * 3.162e-5).max(SILENT);
    let to_amplitude = 4.0 / analysis::SIZE as f64;
    if wants_envelope {
        scratch.envelope.clear();
        for (frequency, level) in scratch.frequency.iter().zip(magnitude.iter()).skip(1) {
            scratch.envelope.add(*frequency, level * to_amplitude);
        }
        scratch.envelope.finish();
    }
    // The peaks and their regions: with the lock, a peak owns the bins down to the lowest
    // between it and each neighbour; without, every bin is its own.
    let peaks = &mut scratch.peaks;
    peaks.clear();
    if settings.lock {
        for k in 1..PARTIALS - 1 {
            let level = magnitude[k];
            if level > floor_level && level > magnitude[k - 1] && level >= magnitude[k + 1] {
                #[allow(clippy::cast_possible_truncation)]
                peaks.push(Peak {
                    bin: k as u16,
                    low: 0,
                    high: 0,
                    gain: 1.0,
                });
            }
        }
        let count = peaks.len();
        for index in 0..count {
            let low = if index == 0 {
                0
            } else {
                let (from, to) = (
                    usize::from(peaks[index - 1].bin),
                    usize::from(peaks[index].bin),
                );
                let mut lowest = from + 1;
                for k in from + 1..to {
                    if magnitude[k] < magnitude[lowest] {
                        lowest = k;
                    }
                }
                lowest
            };
            #[allow(clippy::cast_possible_truncation)]
            {
                peaks[index].low = low as u16;
            }
            if index > 0 {
                #[allow(clippy::cast_possible_truncation)]
                {
                    peaks[index - 1].high =
                        (low.max(1) - 1).max(usize::from(peaks[index - 1].bin)) as u16;
                }
            }
        }
        if let Some(last) = peaks.last_mut() {
            #[allow(clippy::cast_possible_truncation)]
            {
                last.high = (PARTIALS - 1) as u16;
            }
        }
        // ⚠ Each region down to the bins that sound: what is under the floor either side is
        // silence, written as nothing. Then each kept bin's phase as a rotation.
        for peak in peaks.iter_mut() {
            let (mut low, mut high) = (usize::from(peak.low), usize::from(peak.high));
            let bin = usize::from(peak.bin);
            while low < bin && magnitude[low] < floor_level {
                low += 1;
            }
            while high > bin && magnitude[high] < floor_level {
                high -= 1;
            }
            #[allow(clippy::cast_possible_truncation)]
            {
                peak.low = low as u16;
                peak.high = high as u16;
            }
            for k in low..=high {
                let (sin, cos) = sin_cos(scratch.phase[k]);
                scratch.unit[k] = (cos, sin);
            }
        }
    } else {
        for (k, level) in magnitude.iter().enumerate() {
            if *level > floor_level {
                #[allow(clippy::cast_possible_truncation)]
                peaks.push(Peak {
                    bin: k as u16,
                    low: k as u16,
                    high: k as u16,
                    gain: 1.0,
                });
            }
        }
    }
    // Each peak's shared gain: the level warps by harmonic.
    let seed = state.seed;
    for peak in peaks.iter_mut() {
        let p = usize::from(peak.bin);
        let source = scratch.frequency[p];
        let h = if root > 0.0 { source / root } else { 1.0 };
        let mut gain = level_warps(settings, h, seed);
        if let Some(amount) = enhance {
            let level = log2(magnitude[p] * to_amplitude);
            gain *= shape::enhance(level, scratch.envelope.log2_at(source), amount);
        }
        peak.gain = gain;
    }
}

/// ⛔ The level warps that read only a partial's harmonic number.
fn level_warps(settings: &Settings, h: f64, seed: u64) -> f64 {
    let mut gain = 1.0;
    for (warp, amount) in settings.warps {
        gain *= match warp {
            Warp::OddEven => shape::odd_even(h, amount),
            Warp::Partials => shape::partials(h, amount),
            Warp::Tilt => shape::tilt(h, amount),
            Warp::Random => shape::random(h, amount, seed),
            _ => 1.0,
        };
    }
    gain
}

/// Blur: each level the mean of its `reach` neighbours either side, by running sums.
fn blur(levels: &mut [f64], sums: &mut [f64], reach: usize) {
    if reach == 0 || sums.len() < levels.len() + 1 {
        return;
    }
    let count = levels.len();
    sums[0] = 0.0;
    for (k, level) in levels.iter().enumerate() {
        sums[k + 1] = sums[k] + level;
    }
    for (k, level) in levels.iter_mut().enumerate() {
        let from = k.saturating_sub(reach);
        let to = (k + reach + 1).min(count);
        #[allow(clippy::cast_precision_loss)]
        let width = (to - from) as f64;
        *level = (sums[to] - sums[from]) / width;
    }
}

/// ⛔ The level warps on a harmonic source's partials (Smear, Blur, Crush, Enhance and the
/// harmonic ones), each partial's amplitude its final shared level.
#[allow(clippy::too_many_arguments)]
fn shape_partials(
    settings: &Settings,
    state: &mut Voice,
    first: bool,
    reset: bool,
    hop: usize,
    rate: f64,
    wants_envelope: bool,
    enhance: Option<f64>,
    scratch: &mut Scratch,
) {
    let partials = &mut scratch.partials;
    if let Some(amount) = settings.amount(Warp::Smear) {
        if first {
            let c = shape::smear_coefficient(amount, hop, rate);
            for partial in partials.iter_mut() {
                if let Some(held) = state.smear.get_mut(usize::from(partial.index)) {
                    let next = if reset {
                        partial.amplitude
                    } else {
                        f64::from(*held) * c + partial.amplitude * (1.0 - c)
                    };
                    #[allow(clippy::cast_possible_truncation)]
                    {
                        *held = if next > 1e-20 { next as f32 } else { 0.0 };
                    }
                    partial.amplitude = next;
                }
            }
        }
    }
    if let Some(amount) = settings.amount(Warp::Blur) {
        let count = partials.len();
        for (k, partial) in partials.iter().enumerate() {
            scratch.magnitude[k] = partial.amplitude;
        }
        blur(
            &mut scratch.magnitude[..count],
            &mut scratch.sums,
            shape::blur_reach(amount),
        );
        for (k, partial) in partials.iter_mut().enumerate() {
            partial.amplitude = scratch.magnitude[k];
        }
    }
    let peak = partials.iter().fold(0.0_f64, |a, p| a.max(p.amplitude));
    if let Some(amount) = settings.amount(Warp::Crush) {
        for partial in partials.iter_mut() {
            partial.amplitude = shape::crush(partial.amplitude, peak, amount);
        }
    }
    if wants_envelope {
        scratch.envelope.clear();
        for partial in partials.iter() {
            scratch
                .envelope
                .add(partial.multiple * REFERENCE_HZ, partial.amplitude);
        }
        scratch.envelope.finish();
    }
    let seed = state.seed;
    for partial in partials.iter_mut() {
        let mut gain = level_warps(settings, partial.multiple, seed);
        if let Some(amount) = enhance {
            gain *= shape::enhance(
                log2(partial.amplitude),
                scratch.envelope.log2_at(partial.multiple * REFERENCE_HZ),
                amount,
            );
        }
        partial.amplitude *= gain;
    }
}

/// How many harmonics of `note` (lowest copy) fit under `limit`.
fn harmonic_count(note: f64, layout: &wavelyne_wavetable::unison::Layout, limit: f64) -> usize {
    let lowest = layout.ratio[..layout.copies.clamp(1, MAX_UNISON)]
        .iter()
        .fold(f64::INFINITY, |a, b| a.min(*b))
        .max(1.0 / 64.0);
    let reach = limit / (note * lowest).max(1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = reach.clamp(0.0, (PARTIALS - 1) as f64) as usize;
    count
}

/// ⛔ The harmonic series: the position morphing saw → square → triangle → sine.
fn harmonic_partials(
    position: f64,
    note: f64,
    layout: &wavelyne_wavetable::unison::Layout,
    limit: f64,
    scratch: &mut Scratch,
) {
    let count = harmonic_count(note, layout, limit);
    let at = position.clamp(0.0, 1.0) * 3.0;
    let whole = floor(at).min(2.0);
    let mix = at - whole;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let first = whole as usize;
    let pi = core::f64::consts::PI;
    // Each shape's harmonic `h` as a complex amplitude: sine-phase partials of cosines.
    let shape_of = |shape: usize, h: usize| -> (f64, f64) {
        #[allow(clippy::cast_precision_loss)]
        let n = h as f64;
        let odd = h % 2 == 1;
        let (amplitude, flipped) = match shape {
            0 => (2.0 / (pi * n), h.is_multiple_of(2)),
            1 => (if odd { 4.0 / (pi * n) } else { 0.0 }, false),
            2 => (
                if odd { 8.0 / (pi * pi * n * n) } else { 0.0 },
                odd && (h / 2) % 2 == 1,
            ),
            _ => (if h == 1 { 1.0 } else { 0.0 }, false),
        };
        // cos(x − π/2) = sin x; a flip is π more.
        let sign = if flipped { -1.0 } else { 1.0 };
        (0.0, -amplitude * sign)
    };
    let partials = &mut scratch.partials;
    partials.clear();
    for h in 1..=count {
        let (ar, ai) = shape_of(first, h);
        let (br, bi) = shape_of((first + 1).min(3), h);
        let (re, im) = ((br - ar) * mix + ar, (bi - ai) * mix + ai);
        let amplitude = (re * re + im * im).sqrt();
        let unit = if amplitude > SILENT {
            (re / amplitude, im / amplitude)
        } else {
            (1.0, 0.0)
        };
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        partials.push(Partial {
            index: (h - 1) as u16,
            multiple: h as f64,
            amplitude,
            unit,
        });
    }
}

/// ⛔ The table's frame at `position`, its harmonics taken (and its first 64 kept as a mask).
fn table_harmonics(table: Option<&Wavetable>, position: f64, plan: &Plan, scratch: &mut Scratch) {
    scratch.table_amplitude.fill(0.0);
    scratch.table_mask = [0.0; MASK_POINTS];
    let Some(table) = table else {
        return;
    };
    let Some(level) = table.level(0) else {
        return;
    };
    let (a, b, mix) = table.frames_at(position);
    let (first, second) = (level.frame(a), level.frame(b));
    let step = first.len() / TABLE_POINTS;
    if step == 0 || second.len() != first.len() {
        return;
    }
    for (n, slot) in scratch.table.iter_mut().enumerate() {
        let x = f64::from(first[n * step]);
        let y = f64::from(second[n * step]);
        *slot = Complex::new((y - x) * mix + x, 0.0);
    }
    plan.forward(&mut scratch.table);
    let scale = 2.0 / TABLE_POINTS as f64;
    for h in 1..=TABLE_HARMONICS {
        let value = scratch.table[h];
        let amplitude = (value.re * value.re + value.im * value.im).sqrt() * scale;
        scratch.table_amplitude[h] = amplitude;
        scratch.table_unit[h] = if amplitude > SILENT {
            (value.re * scale / amplitude, value.im * scale / amplitude)
        } else {
            (1.0, 0.0)
        };
    }
    let loudest = scratch.table_amplitude[1..=MASK_POINTS]
        .iter()
        .fold(0.0_f64, |a, b| a.max(*b));
    if loudest > SILENT {
        for (point, slot) in scratch.table_mask.iter_mut().enumerate() {
            #[allow(clippy::cast_possible_truncation)]
            let level = (scratch.table_amplitude[point + 1] / loudest) as f32;
            *slot = level;
        }
    }
}

/// ⛔ The table's harmonics as partials.
fn table_partials(
    note: f64,
    layout: &wavelyne_wavetable::unison::Layout,
    limit: f64,
    scratch: &mut Scratch,
) {
    let count = harmonic_count(note, layout, limit).min(TABLE_HARMONICS);
    scratch.partials.clear();
    for h in 1..=count {
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        scratch.partials.push(Partial {
            index: (h - 1) as u16,
            multiple: h as f64,
            amplitude: scratch.table_amplitude[h],
            unit: scratch.table_unit[h],
        });
    }
}

/// ⛔ The image's column at the scan point (`0 ..= 1` across the picture), as partials: row `r`
/// is harmonic `r + 1`.
fn image_partials(
    picture: &ImageSource,
    point: f64,
    note: f64,
    layout: &wavelyne_wavetable::unison::Layout,
    limit: f64,
    scratch: &mut Scratch,
) {
    let count = harmonic_count(note, layout, limit).min(IMAGE_ROWS);
    #[allow(clippy::cast_precision_loss)]
    let last = (picture.columns.max(1) - 1) as f64;
    let at = point.clamp(0.0, 1.0) * last;
    let whole = floor(at);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let first = whole as usize;
    let second = (first + 1).min(picture.columns.max(1) - 1);
    let mix = at - whole;
    scratch.partials.clear();
    for row in 0..count {
        let (a, b) = (picture.level(first, row), picture.level(second, row));
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        scratch.partials.push(Partial {
            index: row as u16,
            multiple: (row + 1) as f64,
            amplitude: (b - a) * mix + a,
            unit: picture.phases.get(row).copied().unwrap_or((1.0, 0.0)),
        });
    }
}

/// ⛔ **Where bin `log2_hz` sits among Vocode's channels**: the channel below it and how far
/// toward the next (`0 ..= 1`) — the triangular overlap of a channel vocoder's band filters, so
/// every bin's two weights sum to one. Under the first channel and over the last, all one's.
fn channel_at(log2_hz: f64) -> (usize, f64) {
    #[allow(clippy::cast_precision_loss)]
    let top = (CHANNELS - 1) as f64;
    let at = ((log2_hz - log2(CHANNEL_FLOOR_HZ)) / CHANNEL_OCTAVES).clamp(0.0, top);
    let whole = floor(at).min(top - 1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    (whole as usize, at - whole)
}

/// ⛔ **Vocode's channel levels**: the other oscillator's amplitude in each channel (the root of
/// its bins' power, each bin shared between its two channels), against the loudest channel.
/// ⛔ Only the heard sound is read here.
fn channel_levels(heard: &[f64], log2_bins: &[f64]) -> [f64; CHANNELS] {
    let mut power = [0.0_f64; CHANNELS];
    for (level, log2_hz) in heard.iter().zip(log2_bins).skip(1) {
        let (below, toward) = channel_at(*log2_hz);
        let energy = level * level;
        power[below] += energy * (1.0 - toward);
        power[below + 1] += energy * toward;
    }
    let loudest = power.iter().fold(0.0_f64, |a, b| a.max(*b));
    if loudest > 0.0 {
        for channel in &mut power {
            *channel = (*channel / loudest).sqrt();
        }
    }
    power
}

/// ⛔ Vocode's fixed tilt at `log2_hz`, `log2` amplitude: +1 an octave about 1 kHz, held at ±2.
fn vocode_tilt(log2_hz: f64) -> f64 {
    (log2_hz - log2(TILT_PIVOT_HZ)).clamp(-TILT_REACH, TILT_REACH)
}

/// ⛔ The gain at every output bin: the band, the spectral filter (with its mix), a channel
/// vocoder's levels, a mask's levels.
fn output_gains(
    settings: &Settings,
    low: Option<f64>,
    high: Option<f64>,
    drawn: Option<&[f32; MASK_POINTS]>,
    log2_bins: &[f64],
    scratch: &mut Scratch,
) {
    let cutoff = settings.cutoff.log2();
    let loudest = [0, 1].map(|slot| {
        scratch.heard_levels[slot]
            .iter()
            .fold(0.0_f64, |a, b| a.max(*b))
    });
    // ⛔ Each vocoding slot's channels, once a frame, from the heard sound alone.
    let channels = [0, 1].map(|slot| {
        settings
            .warps
            .get(slot)
            .filter(|(warp, _)| *warp == Warp::Vocode)
            .map(|_| channel_levels(&scratch.heard_levels[slot], log2_bins))
    });
    let Scratch {
        gains,
        heard_levels,
        table_mask,
        ..
    } = scratch;
    for (k, gain) in gains.iter_mut().enumerate() {
        let lf = log2_bins[k];
        let mut g = shape::band(lf, low, high);
        if settings.filter != Filter::Off {
            let shaped = shape::filter(
                settings.filter,
                lf - cutoff,
                settings.width,
                drawn,
                table_mask,
            );
            g *= (shaped - 1.0) * settings.mix + 1.0;
        }
        for (slot, (warp, amount)) in settings.warps.iter().enumerate() {
            let a = amount.abs();
            match warp {
                Warp::Vocode if a > 0.0 => {
                    if let Some(levels) = &channels[slot] {
                        let (below, toward) = channel_at(lf);
                        let level = (levels[below + 1] - levels[below]) * toward + levels[below];
                        let heard = if level > 0.0 { log2(level) } else { -40.0 };
                        g *= exp2((a * (heard + vocode_tilt(lf))).clamp(-40.0, 5.0));
                    }
                }
                Warp::Mask if a > 0.0 => {
                    let level = if loudest[slot] > 0.0 {
                        let around = heard_levels[slot][k.saturating_sub(1)]
                            + heard_levels[slot][k]
                            + heard_levels[slot][(k + 1).min(heard_levels[slot].len() - 1)];
                        (around / (3.0 * loudest[slot])).min(1.0)
                    } else {
                        0.0
                    };
                    g *= if level > 0.0 {
                        exp2(a * log2(level))
                    } else {
                        0.0
                    };
                }
                _ => {}
            }
        }
        *gain = g;
    }
}

/// What every partial of one copy shares.
#[derive(Clone, Copy, Debug)]
struct Place {
    /// The copy's fundamental, hertz.
    f0: f64,
    /// Its warp spread.
    spread: f64,
    /// Its left and right gains.
    pans: (f64, f64),
    /// An output bin's width, hertz.
    out_bin_hz: f64,
    /// The highest a partial is written.
    limit: f64,
    /// A hop, in seconds.
    hop_seconds: f64,
    /// Whether the output-bin gains apply.
    gains_on: bool,
    /// Whether a formant warp is on.
    formants: bool,
    /// ⛔ Whether the phases restart from the source (a note's first frame, a transient).
    reset: bool,
    /// The copy's seed.
    seed: u64,
    /// The copy's own moment, seconds.
    delay: f64,
}

/// The output-bin gain at fractional bin `q`.
#[inline]
fn gain_at(gains: &[f64], q: f64) -> f64 {
    let whole = floor(q);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let first = whole as usize;
    match (gains.get(first), gains.get(first + 1)) {
        (Some(a), Some(b)) => (b - a) * (q - whole) + a,
        (Some(a), None) => *a,
        _ => 0.0,
    }
}

/// ⛔⛔ **A sample's peaks into one copy's frame**: each peak's region moved whole to its new
/// frequency, its phase carried from the last hop (or reset from the analysis), its neighbours
/// locked to it.
fn write_regions(
    settings: &Settings,
    place: &Place,
    ratio: f64,
    phases: &mut [u16],
    scratch: &mut Scratch,
) {
    let Scratch {
        magnitude,
        frequency,
        phase,
        unit,
        peaks,
        left,
        right,
        gains,
        envelope,
        ..
    } = scratch;
    let half = left.len() - 1;
    let (gl, gr) = place.pans;
    #[allow(clippy::cast_precision_loss)]
    let top = half as f64;
    let scatter_amount = settings.amount(Warp::PhaseScatter).unwrap_or(0.0);
    for peak in peaks.iter() {
        let p = usize::from(peak.bin);
        let (low, high) = (usize::from(peak.low), usize::from(peak.high));
        let source = frequency[p];
        let f = settings.moved(source * ratio, place.f0, place.spread);
        if !(f > 0.0 && f < place.limit) {
            continue;
        }
        let q = f / place.out_bin_hz;
        let mut g = peak.gain;
        if place.gains_on {
            g *= gain_at(gains, q);
        }
        if place.formants {
            g *= settings.formant(envelope, source, f);
        }
        if g.is_nan() || g <= 0.0 {
            continue;
        }
        let advance = fastmath::cycles(f * place.hop_seconds);
        let own = turns(phase[p]);
        let carried = if place.reset {
            own
        } else {
            phases[p].wrapping_add(advance)
        };
        let scatter = if scatter_amount == 0.0 {
            0.0
        } else {
            shape::scatter(source * ratio / place.f0, scatter_amount)
        };
        if settings.lock {
            for k in low..=high {
                phases[k] = carried.wrapping_add(turns(phase[k]).wrapping_sub(own));
            }
            let moment = core::f64::consts::TAU * f * place.delay;
            let (rs, rc) = sin_cos(radians(carried) - phase[p] + scatter + moment);
            let offset = q - source / analysis::BIN_HZ;
            // ⚠ A whole-bin move lands its edges on whole bins give or take a rounding; the
            // edges are taken either way (a region's last bin dropped for a part in 10¹⁴ is half
            // a lobe lost).
            #[allow(clippy::cast_precision_loss)]
            let from = (low as f64 + offset - 1e-9).max(0.0);
            #[allow(clippy::cast_precision_loss)]
            let to = (high as f64 + offset + 1e-9).min(top);
            let mut k = floor(from);
            if k < from {
                k += 1.0;
            }
            // ⛔ The region moves by a fraction of a bin too: its levels read between bins by a
            // four-point Lagrange, and what that read takes from the level after the overlap-add
            // given back (`ShiftGains`). The same fraction for every bin of the region.
            let mix = fraction(-offset);
            let weights = lagrange(mix);
            let g = g * shift_gains().cubic(mix);
            let last = magnitude.len() - 1;
            while k <= to {
                // ⚠ The source bin below `k − offset`, by the region's own fraction (one bin
                // for the whole region, so its edge bins read where its middle ones do).
                let below = floor(k - offset - mix + 0.5).max(0.0);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let b0 = (below as usize).clamp(low.saturating_sub(1), high);
                let at = |step: isize| -> f64 {
                    let index = b0.saturating_add_signed(step).min(last);
                    magnitude[index]
                };
                let m = (weights[0] * at(-1)
                    + weights[1] * at(0)
                    + weights[2] * at(1)
                    + weights[3] * at(2))
                    * g;
                let near = (if mix < 0.5 { b0 } else { b0 + 1 }).clamp(low, high);
                let (ur, ui) = unit[near];
                let (vr, vi) = ((rc * ur - rs * ui) * m, (rc * ui + rs * ur) * m);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let out = k as usize;
                left[out].re += vr * gl;
                left[out].im += vi * gl;
                right[out].re += vr * gr;
                right[out].im += vi * gr;
                k += 1.0;
            }
        } else {
            phases[p] = carried;
            let moment = core::f64::consts::TAU * f * place.delay;
            let (rs, rc) = sin_cos(radians(carried) + scatter + moment);
            let whole = floor(q);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let first = whole as usize;
            let mix = q - whole;
            let m = magnitude[p] * g * shift_gains().linear(mix);
            for (out, share) in [(first, 1.0 - mix), (first + 1, mix)] {
                if out <= half {
                    let (vr, vi) = (rc * m * share, rs * m * share);
                    left[out].re += vr * gl;
                    left[out].im += vi * gl;
                    right[out].re += vr * gr;
                    right[out].im += vi * gr;
                }
            }
        }
    }
}

/// ⛔⛔ **A harmonic source's partials into one copy's frame**, each as the window's lobe at its
/// frequency — and, near DC, its mirror's lobe too.
fn write_partials(
    settings: &Settings,
    place: &Place,
    kernel: &Kernel,
    phases: &mut [u16],
    scratch: &mut Scratch,
) {
    let Scratch {
        partials,
        left,
        right,
        gains,
        envelope,
        ..
    } = scratch;
    let half = left.len() - 1;
    let (gl, gr) = place.pans;
    #[allow(clippy::cast_precision_loss)]
    let reach = REACH as f64;
    let scatter_amount = settings.amount(Warp::PhaseScatter).unwrap_or(0.0);
    for partial in partials.iter() {
        let index = usize::from(partial.index);
        let Some(slot) = phases.get_mut(index) else {
            continue;
        };
        let f = settings.moved(partial.multiple * place.f0, place.f0, place.spread);
        let advance = fastmath::cycles(f * place.hop_seconds);
        *slot = if place.reset {
            if settings.lock {
                0
            } else {
                turns(shape::seeded_phase(place.seed, index as u64))
            }
        } else {
            slot.wrapping_add(advance)
        };
        if !(f > 0.0 && f < place.limit) {
            continue;
        }
        let q = f / place.out_bin_hz;
        let mut g = partial.amplitude * 0.5;
        if place.gains_on {
            g *= gain_at(gains, q);
        }
        if place.formants {
            g *= settings.formant(envelope, partial.multiple * REFERENCE_HZ, f);
        }
        if g.is_nan() || g <= 0.0 {
            continue;
        }
        let moment = core::f64::consts::TAU * f * place.delay;
        let (rs, rc) =
            sin_cos(radians(*slot) + shape::scatter(partial.multiple, scatter_amount) + moment);
        let (ur, ui) = partial.unit;
        let (rr, ri) = (rc * ur - rs * ui, rc * ui + rs * ur);
        let mut k = floor(q - reach);
        if k < q - reach {
            k += 1.0;
        }
        let k = k.max(0.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let first = k as usize;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let last = (floor(q + reach) as usize).min(half);
        for out in first..=last {
            #[allow(clippy::cast_precision_loss)]
            let w = kernel.at(out as f64 - q) * g;
            left[out].re += rr * w * gl;
            left[out].im += ri * w * gl;
            right[out].re += rr * w * gr;
            right[out].im += ri * w * gr;
        }
        // ⚠ The mirror at −q, where it reaches the bins at the bottom.
        if q < reach {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let top = floor(reach - q) as usize;
            for out in 0..=top.min(half) {
                #[allow(clippy::cast_precision_loss)]
                let w = kernel.at(out as f64 + q) * g;
                left[out].re += rr * w * gl;
                left[out].im -= ri * w * gl;
                right[out].re += rr * w * gr;
                right[out].im -= ri * w * gr;
            }
        }
    }
}

impl OscKind for SpectralKind {
    fn prepare(&mut self, rate: f64, voices: usize) {
        let rate = if rate.is_finite() && rate > 0.0 {
            rate
        } else {
            48_000.0
        };
        let size = size_for(rate);
        self.rate = rate;
        // ⚠ Worked out here, once a process, so a frame only ever reads them.
        let _ = shift_gains();
        if size != self.size {
            self.size = size;
            self.hop = size / 4;
            self.plan = Plan::new(size);
            self.kernel = Kernel::new(size);
            self.scratch = Scratch::new(size);
            let hann = |n: usize| {
                #[allow(clippy::cast_precision_loss)]
                let t = core::f64::consts::TAU * n as f64 / size as f64;
                0.5 - 0.5 * t.cos()
            };
            // ⛔ Hann twice over at 75 % sums to 1.5: divided out here.
            #[allow(clippy::cast_precision_loss)]
            let grid = size as f64 / analysis::SIZE as f64;
            self.post_region = (0..size).map(|n| hann(n) * grid / 1.5).collect();
            self.post_kernel = (0..size)
                .map(|n| {
                    let bh = shape::blackman_harris(n, size);
                    if bh > 1e-9 {
                        hann(n) * hann(n) / bh / 1.5
                    } else {
                        0.0
                    }
                })
                .collect();
            self.window = (0..size).map(hann).collect();
            let hop = size / 4;
            self.start_gain = (0..hop)
                .map(|t| {
                    let missing = hann(t + 3 * hop) * hann(t + 3 * hop);
                    1.5 / (1.5 - missing)
                })
                .collect();
            #[allow(clippy::cast_precision_loss)]
            let bin_hz = rate / size as f64;
            self.log2_bins = (0..=size / 2)
                .map(|k| {
                    #[allow(clippy::cast_precision_loss)]
                    let hz = (k as f64).max(0.5) * bin_hz;
                    hz.log2()
                })
                .collect();
            self.voices.clear();
        } else {
            #[allow(clippy::cast_precision_loss)]
            let bin_hz = rate / size as f64;
            for (k, slot) in self.log2_bins.iter_mut().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let hz = (k as f64).max(0.5) * bin_hz;
                *slot = hz.log2();
            }
        }
        if self.voices.len() != voices {
            self.voices = (0..voices).map(|_| Voice::new(size)).collect();
        }
        self.reset();
    }

    fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.fresh = true;
        }
    }

    fn start(&mut self, voice: usize, start: &Start) {
        if let Some(state) = self.voices.get_mut(voice) {
            state.fresh = true;
            state.seed = start.seed;
            let spread = start.random_phase.clamp(0.0, 1.0) * 0.02;
            for (copy, delay) in state.delays.iter_mut().enumerate() {
                *delay = spread * shape::seeded_unit(start.seed, copy as u64);
            }
        }
    }

    fn render(&mut self, voice: usize, frame: &OscFrame<'_>, left: &mut [f64], right: &mut [f64]) {
        let frames = left.len().min(right.len());
        if voice >= self.voices.len() || self.size == 0 {
            return;
        }
        // ⛔ This tick's own controls and the song's tempo, from the frame
        // (`params::kinds::blocks_of`: the spectral block, in field order). The same ramps for
        // every segment of a tick, so taking them again on each segment changes nothing; a frame
        // built without them leaves the last ones (at first, the defaults).
        if let Some(state) = self.voices.get_mut(voice) {
            for (slot, value) in state.controls.iter_mut().zip(frame.controls) {
                *slot = *value;
            }
            if frame.tempo_bpm.is_finite() && frame.tempo_bpm > 0.0 {
                state.tempo = frame.tempo_bpm;
            }
        }
        let rate = self.rate;
        let hop = self.hop;
        let mask = self.size - 1;
        let warps = frame.warps;
        let stages = [warps[0].warp.stage(), warps[1].warp.stage()];
        let shaping = stages
            .iter()
            .any(|stage| matches!(stage, Stage::Amplitude | Stage::Filter));
        let coefficients = [0, 1].map(|slot| {
            if stages[slot] == Stage::Filter {
                // ⚠ At the tick's start, never the segment's: the same however the host cut it.
                waveform::filter_coefficient(
                    warps[slot].warp,
                    warps[slot].amount.at(0).clamp(0.0, 1.0),
                    rate,
                )
            } else {
                0.0
            }
        });
        for i in 0..frames {
            let at = frame.offset + i;
            let fresh = self.voices[voice].fresh;
            if fresh {
                self.preroll(voice, frame, at);
            } else if self.voices[voice].until == 0 {
                if let Some(state) = self.voices.get_mut(voice) {
                    #[allow(clippy::cast_precision_loss)]
                    let moved = state.speed * hop as f64;
                    state.travel += moved;
                    if state.travel.abs() > 1e6 {
                        state.travel = fraction(state.travel);
                    }
                }
                self.frame(voice, frame, at, 0, false);
                if let Some(state) = self.voices.get_mut(voice) {
                    state.until = hop;
                }
            }
            let state = &mut self.voices[voice];
            for (slot, ring) in state.listening.iter_mut().enumerate() {
                #[allow(clippy::cast_possible_truncation)]
                let heard = frame.sources[slot].get(i).copied().unwrap_or(0.0) as f32;
                ring[state.listened] = if heard.is_finite() { heard } else { 0.0 };
            }
            state.listened = (state.listened + 1) & mask;
            let read = state.read;
            let mut l = f64::from(state.left[read]);
            let mut r = f64::from(state.right[read]);
            state.left[read] = 0.0;
            state.right[read] = 0.0;
            state.read = (read + 1) & mask;
            state.until = state.until.saturating_sub(1);
            if let Some(gain) = self.start_gain.get(state.since) {
                l *= gain;
                r *= gain;
                state.since += 1;
            }
            if shaping {
                let theta = state.theta;
                for slot in 0..2 {
                    let warp = warps[slot].warp;
                    let amount = warps[slot].amount.at(at).clamp(0.0, 1.0);
                    match stages[slot] {
                        Stage::Amplitude => {
                            let source = frame.sources[slot].get(i).copied().unwrap_or(0.0);
                            let curve = frame.curves[slot];
                            l = waveform::amplitude_drawn(warp, l, theta, amount, source, curve);
                            r = waveform::amplitude_drawn(warp, r, theta, amount, source, curve);
                        }
                        Stage::Filter => {
                            let [fl, fr] = &mut state.filters[slot];
                            l = waveform::filter(warp, l, coefficients[slot], fl);
                            r = waveform::filter(warp, r, coefficients[slot], fr);
                        }
                        _ => {}
                    }
                }
                state.theta = fraction(theta + frame.increment.at(at));
            }
            if l.is_finite() && r.is_finite() {
                left[i] += l;
                right[i] += r;
            }
        }
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
