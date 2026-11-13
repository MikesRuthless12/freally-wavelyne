//! ⛔⛔ **A sample, analysed once, off the audio thread** — what the spectral kind resynthesises
//! from: every frame's magnitudes, phases and instantaneous frequencies, the frames where a
//! transient lands, and the sample's own pitch.
//!
//! ## The grid
//!
//! Every sample is first brought to [`RATE`] (`crate::sample::at_rate`, the one resampler) and
//! summed to mono, so every analysis has the same bins whatever the file's rate was: [`SIZE`]
//! points, a periodic Hann window, hop [`HOP`] (75 % overlap). ⚠ **Zero-phase**: each windowed
//! frame is turned by half its length before the transform, so a steady partial's main lobe has
//! one phase across its bins — which is what lets a voice carry a partial's phase from one bin
//! to its neighbour when the partial drifts (`super`, *phase lock*). Frame `j` is centred on
//! sample `(j − 1) · HOP`: frame 1 is the sample's first instant, frame 0 the window that only
//! just reaches it.
//!
//! ## ⛔ D10 — transients frame by frame, never two streams
//!
//! *Patents file, D10* (US 10,430,154, a precaution until the owner's attorney has read it):
//! - a transient is found **frame by frame** by one broadband onset function: the rectified
//!   complex-domain difference (Bello et al. 2005; Dixon 2006) — each bin's distance from where
//!   the two frames before it predicted it (magnitude held, phase advanced at its own rate),
//!   summed over the bins that rose, against the frames' level. That is spectral flux with phase
//!   deviation in one number a frame;
//! - a frame whose onset stands over its neighbourhood's median is a transient frame, with a
//!   strength; at it, a voice re-initialises its phases from this analysis (phase reset, Röbel
//!   2003) and applies the transient's gain as a real gain on the frame's bins (D3);
//! - ⛔ **no spectral peak is ever classed tonal or transient**, and nothing is split into two
//!   streams: the flag is the frame's, and every bin of it is treated alike.
//!   `transients_are_whole_frames_found_by_one_broadband_onset` pins it.
//!
//! ## Bounds
//!
//! At most [`MAX_SECONDS`] of a sample are kept (eight bytes a bin: about 15 MB at the limit);
//! a longer one is analysed up to there. An empty sample is no analysis.

use std::sync::Arc;

use wavelyne_studio::yin::{window_for, Yin};

use super::fastmath;
use crate::complex::Complex;
use crate::fft::Plan;
use crate::sample::{self, SampleData};

/// ⛔ The analysis rate: every sample is brought here first.
pub const RATE: f64 = 48_000.0;
/// Points per frame.
pub const SIZE: usize = 2_048;
/// How far a frame moves: a quarter of one.
pub const HOP: usize = SIZE / 4;
/// Bins from DC to Nyquist.
pub const BINS: usize = SIZE / 2 + 1;
/// How far apart two bins are, in hertz.
pub const BIN_HZ: f64 = RATE / SIZE as f64;
/// ⛔ The longest stretch of a sample kept.
pub const MAX_SECONDS: f64 = 20.0;
/// A frame's span of the source, in seconds.
pub const SECONDS_PER_FRAME: f64 = HOP as f64 / RATE;
/// ⛔ The pitch a sample with none plays at its own speed: middle C.
pub const DEFAULT_ROOT_HZ: f64 = 261.625_565_300_598_6;
/// A bin's deviation from its centre is kept in these steps a bin.
const DEVIATION_STEPS: f64 = 8_192.0;
/// The widest deviation kept, in bins.
const DEVIATION_LIMIT: f64 = 3.999;
/// How many frames either side the onset's median is taken over.
const MEDIAN_REACH: usize = 6;
/// How far over its median a frame's onset must stand: `onset > SCALE · median + LIFT`.
const MEDIAN_SCALE: f64 = 1.5;
/// The onset's floor above the median.
const MEDIAN_LIFT: f64 = 0.06;
/// The fewest frames between two transients (about 32 ms).
const SPACING: usize = 3;
/// How many frames of the sample the pitch is looked for in.
const PITCH_FRAMES: usize = 48;

/// ⛔ **One bin of one frame**: its magnitude, its phase as 16-bit turns, and how far its
/// instantaneous frequency sits from the bin's centre. Eight bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bin {
    /// The magnitude, as the transform gives it (a sinusoid of amplitude `a` on a bin: `a ·
    /// SIZE / 4`).
    pub magnitude: f32,
    /// The phase, in 16-bit turns (`fastmath::radians`).
    pub phase: u16,
    /// The instantaneous frequency's distance from the bin's centre, in
    /// `1 / DEVIATION_STEPS` of a bin.
    pub deviation: i16,
}

impl Bin {
    /// ⛔ This bin's instantaneous frequency, in hertz, as bin `bin`.
    #[must_use]
    pub fn frequency(self, bin: usize) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let centre = bin as f64;
        (f64::from(self.deviation) / DEVIATION_STEPS + centre) * BIN_HZ
    }
}

/// ⛔⛔ **A sample's analysis**, shared by `Arc`: built off the audio thread, only read on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Analysis {
    /// How many frames.
    frames: usize,
    /// `frames × BINS` bins, frame by frame.
    bins: Vec<Bin>,
    /// Each frame's onset — the broadband onset function, against the frames' level.
    onsets: Vec<f32>,
    /// Each frame's transient strength, `0 ..= 1`; 0 is no transient.
    transients: Vec<f32>,
    /// The sample's own pitch, in hertz.
    root_hz: f64,
    /// The sample's length at [`RATE`], in samples.
    length: usize,
}

/// The periodic Hann window, `n` of `size`.
fn hann(n: usize, size: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let travel = n as f64 / size as f64;
    0.5 - 0.5 * (core::f64::consts::TAU * travel).cos()
}

/// A phase wrapped into `−π ..= π`.
fn principal(phase: f64) -> f64 {
    let turns = phase / core::f64::consts::TAU;
    phase - core::f64::consts::TAU * turns.round()
}

impl Analysis {
    /// ⛔ **Analyse `sample`** — its first [`MAX_SECONDS`], at [`RATE`], in mono. `None` for an
    /// empty one. Off the audio thread: it allocates and takes a while.
    #[must_use]
    pub fn of(sample: &Arc<SampleData>) -> Option<Self> {
        let data = sample::at_rate(sample, RATE);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let limit = (MAX_SECONDS * RATE) as usize;
        let length = data.frames().min(limit);
        if length == 0 {
            return None;
        }
        let (left, right) = (data.lane(0), data.lane(1));
        let mono: Vec<f64> = (0..length)
            .map(|n| 0.5 * (f64::from(left[n]) + f64::from(right[n])))
            .collect();
        Some(Self::of_mono(&mono))
    }

    /// The analysis of `mono`, already at [`RATE`] and within bounds.
    fn of_mono(mono: &[f64]) -> Self {
        let length = mono.len();
        let frames = length.div_ceil(HOP) + 3;
        let plan = Plan::new(SIZE);
        let window: Vec<f64> = (0..SIZE).map(|n| hann(n, SIZE)).collect();
        let mut spectrum = vec![Complex::ZERO; SIZE];
        let mut bins = vec![Bin::default(); frames * BINS];
        let mut onsets = vec![0.0_f32; frames];
        let mut rises = vec![0.0_f64; frames];
        let mut levels = vec![0.0_f64; frames];
        // The two frames before this one, for the deviation and the onset's prediction.
        let mut last = vec![Complex::ZERO; BINS];
        let mut before = vec![Complex::ZERO; BINS];
        let advance = core::f64::consts::TAU * HOP as f64 / SIZE as f64;
        for frame in 0..frames {
            #[allow(clippy::cast_possible_wrap)]
            let start = (frame as isize - 1) * HOP as isize - (SIZE / 2) as isize;
            for (n, slot) in window.iter().enumerate() {
                let at = start + n as isize;
                let x = if at >= 0 {
                    #[allow(clippy::cast_sign_loss)]
                    mono.get(at as usize).copied().unwrap_or(0.0)
                } else {
                    0.0
                };
                // ⚠ Zero-phase: the window's centre goes to index 0.
                spectrum[(n + SIZE / 2) % SIZE] = Complex::new(x * slot, 0.0);
            }
            plan.forward(&mut spectrum);
            let row = &mut bins[frame * BINS..(frame + 1) * BINS];
            let (mut rise, mut level) = (0.0, 0.0);
            for (k, bin) in row.iter_mut().enumerate() {
                let value = spectrum[k];
                let magnitude = value.abs();
                let phase = value.arg();
                #[allow(clippy::cast_precision_loss)]
                let expected = advance * k as f64;
                let deviation = if frame == 0 || last[k] == Complex::ZERO {
                    0.0
                } else {
                    principal(phase - last[k].arg() - expected) / advance
                };
                #[allow(clippy::cast_possible_truncation)]
                let steps =
                    (deviation.clamp(-DEVIATION_LIMIT, DEVIATION_LIMIT) * DEVIATION_STEPS).round()
                        as i16;
                #[allow(clippy::cast_possible_truncation)]
                let narrowed = magnitude as f32;
                *bin = Bin {
                    magnitude: narrowed,
                    phase: fastmath::turns(phase),
                    deviation: steps,
                };
                // The onset: each bin against the two frames before it.
                if frame >= 2 {
                    let held = last[k].abs();
                    if magnitude >= held {
                        let predicted =
                            Complex::from_angle(2.0 * last[k].arg() - before[k].arg()) * held;
                        rise += (value - predicted).abs();
                    }
                }
                level += magnitude + last[k].abs();
            }
            rises[frame] = rise;
            levels[frame] = level;
            core::mem::swap(&mut before, &mut last);
            last.copy_from_slice(&spectrum[..BINS]);
        }
        // ⛔ The onset: the rise against the frames' own level and a tenth of the sample's
        // loudest — so a hit counts against what is sounding, and a slow fade out of silence
        // (whose every step is a large share of almost nothing) does not.
        let loudest = levels.iter().fold(0.0_f64, |a, b| a.max(*b));
        for ((onset, rise), level) in onsets.iter_mut().zip(&rises).zip(&levels) {
            let against = level + 0.1 * loudest;
            #[allow(clippy::cast_possible_truncation)]
            {
                *onset = if against > 1e-9 {
                    (rise / against) as f32
                } else {
                    0.0
                };
            }
        }
        let transients = Self::pick(&onsets, &bins);
        Self {
            frames,
            bins,
            onsets,
            transients,
            root_hz: Self::pitch(mono),
            length,
        }
    }

    /// ⛔ **The transient frames**: an onset standing over its neighbourhood's median, a local
    /// peak, in a frame that is not silence, no nearer the last than [`SPACING`]. Its strength
    /// is how far over the line it stands, against the line.
    fn pick(onsets: &[f32], bins: &[Bin]) -> Vec<f32> {
        let frames = onsets.len();
        let mut out = vec![0.0_f32; frames];
        let mut window: Vec<f32> = Vec::with_capacity(2 * MEDIAN_REACH + 1);
        let mut last: Option<usize> = None;
        // A frame quieter than −90 dB of a full-scale sine is silence.
        let quiet = 10f64.powf(-90.0 / 20.0) * SIZE as f64 / 4.0;
        for frame in 2..frames {
            let onset = f64::from(onsets[frame]);
            window.clear();
            window.extend_from_slice(
                &onsets[frame.saturating_sub(MEDIAN_REACH)..(frame + MEDIAN_REACH + 1).min(frames)],
            );
            window.sort_by(f32::total_cmp);
            let median = f64::from(window[window.len() / 2]);
            let line = MEDIAN_SCALE * median + MEDIAN_LIFT;
            let peak = onset >= f64::from(onsets[frame - 1])
                && onset >= f64::from(onsets.get(frame + 1).copied().unwrap_or(0.0));
            let loud = bins[frame * BINS..(frame + 1) * BINS]
                .iter()
                .map(|bin| f64::from(bin.magnitude))
                .fold(0.0_f64, f64::max)
                > quiet;
            if onset > line && peak && loud {
                #[allow(clippy::cast_possible_truncation)]
                let strength = ((onset - line) / line).clamp(0.0, 1.0) as f32;
                match last {
                    Some(at) if frame - at < SPACING => {
                        if strength > out[at] {
                            out[at] = 0.0;
                            out[frame] = strength.max(f32::EPSILON);
                            last = Some(frame);
                        }
                    }
                    _ => {
                        out[frame] = strength.max(f32::EPSILON);
                        last = Some(frame);
                    }
                }
            }
        }
        out
    }

    /// ⛔ **The sample's own pitch**: the studio's one YIN on up to [`PITCH_FRAMES`] frames
    /// spread across it, the median of those with a pitch; middle C when none has one.
    fn pitch(mono: &[f64]) -> f64 {
        #[allow(clippy::cast_possible_truncation)]
        let rate = RATE as f32;
        let window = window_for(rate);
        let mut yin = Yin::new(rate, window);
        if mono.len() < window {
            return DEFAULT_ROOT_HZ;
        }
        let span = mono.len() - window;
        let mut frame = vec![0.0_f32; window];
        let mut found: Vec<f32> = Vec::new();
        for step in 0..PITCH_FRAMES {
            let start = span * step / (PITCH_FRAMES - 1).max(1);
            for (slot, value) in frame.iter_mut().zip(&mono[start..start + window]) {
                #[allow(clippy::cast_possible_truncation)]
                let narrowed = *value as f32;
                *slot = narrowed;
            }
            if let Some((hz, _)) = yin.detect(&frame) {
                found.push(hz);
            }
        }
        if found.is_empty() {
            return DEFAULT_ROOT_HZ;
        }
        found.sort_by(f32::total_cmp);
        f64::from(found[found.len() / 2])
    }

    /// How many frames.
    #[must_use]
    pub const fn frames(&self) -> usize {
        self.frames
    }

    /// ⛔ Frame `frame`'s [`BINS`] bins; empty past the end.
    #[must_use]
    pub fn frame(&self, frame: usize) -> &[Bin] {
        self.bins
            .get(frame * BINS..(frame + 1) * BINS)
            .unwrap_or(&[])
    }

    /// Frame `frame`'s transient strength, `0 ..= 1` (0: none, and past the end).
    #[must_use]
    pub fn transient(&self, frame: usize) -> f32 {
        self.transients.get(frame).copied().unwrap_or(0.0)
    }

    /// Frame `frame`'s onset.
    #[must_use]
    pub fn onset(&self, frame: usize) -> f32 {
        self.onsets.get(frame).copied().unwrap_or(0.0)
    }

    /// ⛔ The sample's own pitch, in hertz.
    #[must_use]
    pub const fn root_hz(&self) -> f64 {
        self.root_hz
    }

    /// ⛔ The frame of the sample's first instant: where a scan starts.
    #[must_use]
    pub const fn first(&self) -> f64 {
        1.0
    }

    /// ⛔ The frame of the sample's last instant: where a scan ends.
    #[must_use]
    pub fn last(&self) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let end = self.length as f64 / HOP as f64;
        1.0 + end
    }

    /// The sample's length at [`RATE`], in seconds.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let length = self.length as f64;
        length / RATE
    }

    /// ⛔ For a test or a face: the analysis of samples already at [`RATE`], mono.
    #[must_use]
    pub fn of_samples(mono: &[f64]) -> Option<Self> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let limit = (MAX_SECONDS * RATE) as usize;
        let mono = &mono[..mono.len().min(limit)];
        (!mono.is_empty()).then(|| Self::of_mono(mono))
    }
}
