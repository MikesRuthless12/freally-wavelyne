//! ⛔⛔ **`Wavelyne Transient Shaper`** (TASK-630) — attack and sustain, over one to four bands,
//! or spectrally, frequency by frequency.
//!
//! ## The envelope mode — the shaper as it was, grown
//!
//! ▶ **Transients are found by how fast the level rises, never by an absolute level.** A fast
//! and a slow envelope of one detector, and their RATIO: a quiet hit and a loud one are the same
//! ratio, so they get the same treatment (`a_transient_shaper_is_level_independent`).
//!
//! - **Attack** and **Sustain** (dB either way), **Fast Time** and **Slow Time** (the shortest rise
//!   heard and the longest that still counts as one), **Detect** (peak or RMS) and the sidechain
//!   high-pass — the device as it was, to the bit at its old controls (`legacy_*`).
//! - **Attack Sensitivity** and **Sustain Sensitivity**: how sharp a rise must be to count as an
//!   attack, and how deep a fall as sustain — 100 % every one (the old device), 0 % only rises of
//!   12 dB over the slow envelope and more.
//! - **Attack Shape**: *Follow* (the old law: the gain follows the envelopes' ratio, so a boosted
//!   attack also shortens the tail), *Sharp* (an instant spike falling over a fifth of the Attack
//!   Time), *Ramp* (an instant rise and a straight fall over the Attack Time), *Soft* (a slower rise,
//!   an eighth of the Attack Time, and a fall over half of it, for sources that are not drums).
//! - **Sustain Shape**, from each onset over the **Sustain Time**: *Follow* (the old law), *Linear*,
//!   *Curve* (bending with the sustain amount: a boost holds longer, a cut lets go sooner) and *Soft*
//!   (a softened peak and a straight fall, the weight moved toward the tail).
//! - **Bands** 1 (the old wideband shaper) to 4, split by Linkwitz-Riley crossovers corrected to sum
//!   flat (`the_bands_sum_flat`); each band its own detector, an **attack offset**, a
//!   **sensitivity** and an **on/off** that leaves its audio playing; the lower bands' times run
//!   longer (×1.5 at the bottom to ×⅔ at the top).
//! - **The guard** (Clip Guard on): *Before Output* — the old one, the shaped signal held at full
//!   scale before the mix and the output; *Clip* — after the mix and the output, held at −0.1 dBFS;
//!   *Limit* — after them, a zero-latency limiter to −0.1 dBFS. Off, the over reading says how far
//!   over full scale it went. **Auto Pad** turns the output down as the attack boost grows.
//! - **Channels** (left/right or mid/side), **Stereo Link** (dual mono to linked), **Stereo Lean**
//!   (one channel shaped more than the other), **Mix**, **Output**, **Delta** (only the change).
//!
//! ## The spectral mode — frequency by frequency (⛔ patents: D3 and D10)
//!
//! Each channel's STFT (`crate::stft`, the pair in one FFT). Per frame:
//! 1. each bin's level, against its own slow follower: the bin's **rise**;
//! 2. ⛔ **D10 — a transient is found frame by frame by a broadband onset function**: the
//!    detection-weighted mean rise (the **Detect Low Cut**, **Detect High Cut** and **Detector Tilt**
//!    curve), over its own recent average, past a threshold set by the Attack Sensitivity. No
//!    spectral peak is ever classed tonal or transient by its stability or phase into two streams;
//! 3. on such a frame, each bin moves by its own rise — **only where the transient is** — widened by
//!    **Precision** (low for percussive sources, high for harmonic ones) and held by a per-bin
//!    envelope that recovers over the **Attack Time**, tilted by **Recovery Tilt**;
//! 4. ⛔ **D3 — the gain is a real number multiplied onto the complex bins**, then the inverse FFT
//!    and the weighted overlap-add. Never a minimum-phase response built from the gains (no Hilbert
//!    transform, no cepstrum) convolved with the signal; low latency is a shorter window at the full
//!    rate (**Window Size**), never subsampled sub-bands. **Attack** is the depth: + boosts, − cuts.
//!    **Update Rate** hops a quarter, an eighth or a sixteenth of the window.
//!
//! ⚠ The latency is the window (256, 512 or 1 024 samples), declared. ⚠ A minimum-phase mode is
//! not built: the only way to it from per-bin gains is the construction D3 forbids.

use super::gate::linked;
use super::{transient_shaper, Sidechain};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{DryPath, Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::LinkwitzRiley;
use crate::level;
use crate::stft::Stft;

// `Wavelyne Transient Shaper`'s control indices, in panel order.
/// Attack shaping, in decibels either way.
pub(super) const ATTACK: usize = 0;
/// Sustain shaping.
pub(super) const SUSTAIN: usize = 1;
/// The fast envelope's time.
pub(super) const FAST_TIME: usize = 2;
/// The slow envelope's time.
pub(super) const SLOW_TIME: usize = 3;
/// Peak or RMS.
pub(super) const DETECT: usize = 4;
/// Sidechain high-pass.
pub(super) const SIDECHAIN_HPF: usize = 5;
/// Whether to guard against clipping.
pub(super) const CLIP_GUARD: usize = 6;
/// Dry/wet.
pub(super) const MIX: usize = 7;
/// Output.
pub(super) const OUTPUT: usize = 8;
// ⛔⛔ TASK-630 from here, APPENDED: the nine above keep their places, ids and ranges.
/// Envelope or spectral.
pub(super) const MODE: usize = 9;
/// The attack's shape.
pub(super) const ATTACK_SHAPE: usize = 10;
/// How long the attack gain takes to come back.
pub(super) const ATTACK_TIME: usize = 11;
/// The sustain's shape.
pub(super) const SUSTAIN_SHAPE: usize = 12;
/// How long the sustain gain takes to come back.
pub(super) const SUSTAIN_TIME: usize = 13;
/// How sharp a rise must be to count as an attack.
pub(super) const ATTACK_SENSITIVITY: usize = 14;
/// How deep a fall must be to count as sustain.
pub(super) const SUSTAIN_SENSITIVITY: usize = 15;
/// Where the guard sits and what it does.
pub(super) const GUARD_MODE: usize = 16;
/// Pad the output as the attack boost grows.
pub(super) const AUTO_PAD: usize = 17;
/// One to four bands.
pub(super) const BANDS: usize = 18;
/// The first crossover; the next two follow it.
pub(super) const CROSSOVER_1: usize = 19;
/// Each band's attack offset, from here.
pub(super) const BAND_ATTACK: usize = 22;
/// Each band's sensitivity, from here.
pub(super) const BAND_SENSITIVITY: usize = 26;
/// Each band's shaping on or off, from here.
pub(super) const BAND_ACTIVE: usize = 30;
/// How narrow each spectral cut or boost is.
pub(super) const PRECISION: usize = 34;
/// Which end of the spectrum recovers more slowly.
pub(super) const RECOVERY_TILT: usize = 35;
/// The spectral analysis window.
pub(super) const WINDOW_SIZE: usize = 36;
/// How often the spectral gains update.
pub(super) const UPDATE_RATE: usize = 37;
/// The spectral detector's low cut.
pub(super) const DETECT_LOW_CUT: usize = 38;
/// The spectral detector's high cut.
pub(super) const DETECT_HIGH_CUT: usize = 39;
/// The spectral detector's tilt.
pub(super) const DETECTOR_TILT: usize = 40;
/// Left/right or mid/side.
pub(super) const CHANNEL_MODE: usize = 41;
/// The stereo link.
pub(super) const STEREO_LINK: usize = 42;
/// How much more one channel is shaped than the other.
pub(super) const STEREO_LEAN: usize = 43;
/// Hear only the change.
pub(super) const DELTA: usize = 44;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = DELTA + 1;

/// ⛔ The attack shapes, in panel order (names ours).
pub(crate) const ATTACK_SHAPES: [&str; 4] = ["Follow", "Sharp", "Ramp", "Soft"];
/// ⛔ The sustain shapes, in panel order.
pub(crate) const SUSTAIN_SHAPES: [&str; 4] = ["Follow", "Linear", "Curve", "Soft"];
/// ⛔ The guard's modes, in panel order.
pub(crate) const GUARD_MODES: [&str; 3] = ["Before Output", "Clip", "Limit"];
/// The spectral windows, in samples, in panel order.
const WINDOWS: [usize; 3] = [256, 512, 1_024];
/// The spectral overlaps, in panel order (a quarter, an eighth, a sixteenth of the window).
const OVERLAPS: [usize; 3] = [4, 8, 16];
/// The most bands.
const MAX_BANDS: usize = 4;
/// The crossovers that takes.
const CROSSOVERS: usize = MAX_BANDS - 1;
/// Each crossover is LR4.
const SECTIONS: usize = 2;
/// ⛔ The smallest ratio between two crossovers — clamped, so dragging one past the next stops.
const MIN_SPREAD: f64 = 1.05;
/// ⛔ How far over the slow envelope a rise must go to count at 0 % sensitivity, in dB.
const SENSITIVITY_RANGE_DB: f64 = 12.0;
/// An onset, for the sustain shapes: the attack measure past this…
const ONSET: f64 = 0.25;
/// …after having fallen under this.
const REARM: f64 = 0.05;
/// The share of the sustain time *Soft* spends rising.
const SOFT_RISE: f64 = 0.25;
/// ⛔ The guard's ceiling, in dBFS.
const GUARD_CEILING_DB: f64 = -0.1;
/// The guard limiter's release, in seconds.
const GUARD_RELEASE_S: f64 = 0.05;
/// ⚠ How much longer the lowest band's times run than the wideband's (and shorter the highest's).
const BAND_TIME_SPREAD: f64 = 1.5;
/// ⛔ A bin's rise past the threshold that takes the full depth, in dB.
const FULL_RISE_DB: f64 = 12.0;
/// How fast a bin's follower climbs to a louder bin, in seconds.
const SPECTRAL_RISE_S: f64 = 0.02;
/// How fast it falls to a quieter one.
const SPECTRAL_FALL_S: f64 = 0.08;
/// How slowly the onset function's own average moves, in seconds.
const ONSET_AVERAGE_S: f64 = 0.2;
/// ⛔ The onset threshold at 100 % sensitivity, in dB of mean rise over its average…
const ONSET_FLOOR_DB: f64 = 1.0;
/// …and how much higher it is at 0 %.
const ONSET_RANGE_DB: f64 = 6.0;
/// How many bins each side the widest spread reaches, at a 1 024-sample window.
const SPREAD_BINS_AT_1024: f64 = 8.0;
/// ⚠ The octaves either side of 1 kHz over which Recovery Tilt reaches its full ×4.
const RECOVERY_TILT_OCTAVES: f64 = 5.0;
/// The bins of the longest window.
const MAX_BINS: usize = 1_024 / 2 + 1;
/// ⚠ The quietest a bin is heard, in dB of the transform's magnitude (a full-scale tone is about
/// +42): below it a bin is silence, and silence's jumps are not transients.
const SPECTRAL_FLOOR_DB: f64 = -100.0;

/// ⛔ `Wavelyne Transient Shaper`'s readings for its face ([`StockDevice::readings`]).
pub(crate) mod reading {
    /// The shaper's gain at the end of the block, in dB (the wideband one, or band 1's).
    pub(crate) const GAIN_DB: usize = 0;
    /// The guard's deepest reduction this block, in dB (≤ 0).
    pub(crate) const GUARD_DB: usize = 1;
    /// With the guard off, how far over full scale the output went this block, in dB (≥ 0).
    pub(crate) const OVER_DB: usize = 2;
    /// The output's peak since the last reset, in dBFS — what the trim to full scale reads.
    pub(crate) const HELD_PEAK_DB: usize = 3;
    /// The input's peak this block, in dBFS.
    pub(crate) const IN_PEAK_DB: usize = 4;
    /// The automatic pad, in dB (≤ 0).
    pub(crate) const PAD_DB: usize = 5;
    /// The spectral onset function over its average, in dB.
    pub(crate) const ONSET_DB: usize = 6;
}

/// ⛔ **How far over the slow envelope a rise must be to count**, as a ratio, at `percent`
/// sensitivity — exactly 1 at 100 %, which is the old device.
pub(crate) fn sensitivity_ratio(percent: f64) -> f64 {
    level::from_db((1.0 - percent.clamp(0.0, 100.0) / 100.0) * SENSITIVITY_RANGE_DB)
}

/// ⛔ **The sustain envelope** of `shape` (an index of [`SUSTAIN_SHAPES`]) at `x`, the time since
/// the onset over the sustain time: 1 is the full sustain gain, 0 none.
pub(crate) fn sustain_curve(shape: usize, x: f64, sustain_db: f64) -> f64 {
    let x = x.max(0.0);
    match shape {
        1 => (1.0 - x).clamp(0.0, 1.0),
        // ⚠ A boost bends it to hold longer, a cut to let go sooner.
        2 => (1.0 - x)
            .clamp(0.0, 1.0)
            .powf(2.0_f64.powf(-sustain_db / 10.0)),
        3 => {
            if x < SOFT_RISE {
                0.5 * (1.0 - (core::f64::consts::PI * x / SOFT_RISE).cos())
            } else {
                (1.0 - (x - SOFT_RISE) / (1.0 - SOFT_RISE)).clamp(0.0, 1.0)
            }
        }
        _ => 0.0,
    }
}

/// ⛔ **The trim to full scale**: the Output that puts a held peak of `peak_dbfs` at 0 dBFS, from
/// `output_db` — what the face's one-click trim applies. ⚠ Test-only until the face (TASK-635)
/// calls it; the held peak it reads is [`reading::HELD_PEAK_DB`].
#[cfg(test)]
pub(crate) fn trim_to_full_scale(output_db: f64, peak_dbfs: f64) -> f64 {
    (output_db - peak_dbfs).clamp(-24.0, 12.0)
}

/// ⛔ **One band's law, as one block reads it.**
#[derive(Clone, Copy, Debug)]
struct ShapeLaw {
    /// The attack gain, in dB.
    attack_db: f64,
    /// The sustain gain, in dB.
    sustain_db: f64,
    /// How far over the slow envelope an attack must rise ([`sensitivity_ratio`]).
    attack_ratio: f64,
    /// And how deep sustain must fall.
    sustain_ratio: f64,
    /// An index of [`ATTACK_SHAPES`].
    attack_shape: usize,
    /// An index of [`SUSTAIN_SHAPES`].
    sustain_shape: usize,
    /// *Sharp*'s per-sample fall.
    sharp_fall: f64,
    /// *Ramp*'s per-sample step down.
    ramp_step: f64,
    /// *Soft*'s rise coefficient.
    soft_rise: f64,
    /// *Soft*'s fall coefficient.
    soft_fall: f64,
    /// The sustain time, in samples.
    sustain_samples: f64,
    /// Whether this band is shaped at all.
    active: bool,
    /// The detector's law.
    detection: Detection,
    /// The fast envelope, in seconds.
    fast_s: f64,
    /// The slow envelope, in seconds.
    slow_s: f64,
}

/// A one-pole coefficient for `seconds`.
fn pole(seconds: f64, sample_rate: f64) -> f64 {
    if seconds <= 0.0 {
        0.0
    } else {
        (-1.0 / (seconds * sample_rate)).exp()
    }
}

/// ⛔ **One step of the attack envelope** of `shape`: `rise` is the attack measure now (≥ 0).
fn attack_step(shape: usize, envelope: f64, rise: f64, law: &ShapeLaw) -> f64 {
    match shape {
        1 => rise.max(envelope * law.sharp_fall),
        2 => rise.max(envelope - law.ramp_step),
        _ => {
            let coefficient = if rise > envelope {
                law.soft_rise
            } else {
                law.soft_fall
            };
            coefficient.mul_add(envelope - rise, rise)
        }
    }
}

/// ⛔⛔ **One detector and its envelopes** — a band on one channel, or on a linked pair.
#[derive(Clone, Copy, Debug)]
struct ShaperLane {
    /// The fast envelope.
    fast: Follower,
    /// The slow envelope.
    slow: Follower,
    /// The attack envelope, `0 ..= 1` (the shapes other than *Follow*).
    attack: f64,
    /// Samples since the last onset (infinite before the first).
    since: f64,
    /// Whether an onset may fire.
    armed: bool,
    /// The gain it last gave, in dB.
    gain_db: f64,
}

impl ShaperLane {
    /// A lane at `sample_rate` — the old device's two followers.
    fn new(sample_rate: f64) -> Self {
        Self {
            fast: Follower::new(Detection::Peak, 0.003, 0.003, sample_rate),
            slow: Follower::new(Detection::Peak, 0.12, 0.12, sample_rate),
            attack: 0.0,
            since: f64::INFINITY,
            armed: true,
            gain_db: 0.0,
        }
    }

    /// Empty it.
    fn reset(&mut self) {
        self.fast.reset();
        self.slow.reset();
        self.attack = 0.0;
        self.since = f64::INFINITY;
        self.armed = true;
        self.gain_db = 0.0;
    }

    /// Point the followers at `law`'s, once a block — the old device's arithmetic.
    fn hear_through(&mut self, law: &ShapeLaw, sample_rate: f64) {
        self.fast.set_detection(law.detection);
        self.slow.set_detection(law.detection);
        self.fast.set_times(law.fast_s, law.fast_s, sample_rate);
        self.slow.set_times(law.slow_s, law.slow_s, sample_rate);
    }

    /// ⛔⛔ **One sample**: the gain, in dB, for what `sensed` says.
    fn tick(&mut self, sensed: f64, law: &ShapeLaw) -> f64 {
        let fast = self.fast.process(sensed);
        let slow = self.slow.process(sensed);
        // ⛔ **Threshold-free and level-independent**, which is the row's claim and the reason
        // this is not a compressor with the knobs renamed. The difference between two envelopes
        // is a *ratio*, so a quiet transient and a loud one get the same treatment.
        let ratio = if slow > 1e-9 { fast / slow } else { 1.0 };
        let transient = if ratio >= law.attack_ratio {
            (ratio / law.attack_ratio - 1.0).clamp(-1.0, 1.0)
        } else if ratio >= 1.0 {
            0.0
        } else {
            (ratio - 1.0).clamp(-1.0, 1.0)
        };
        let body = if ratio > 1.0 {
            (1.0 - ratio).clamp(-1.0, 1.0)
        } else {
            (1.0 - ratio * law.sustain_ratio).clamp(0.0, 1.0)
        };
        if law.attack_shape == 0 && law.sustain_shape == 0 {
            // ⚠ The old device's expression, to the bit.
            self.gain_db = law.attack_db.mul_add(transient, law.sustain_db * body);
            return self.gain_db;
        }
        let attack = if law.attack_shape == 0 {
            law.attack_db * transient
        } else {
            self.attack = attack_step(law.attack_shape, self.attack, transient.max(0.0), law);
            law.attack_db * self.attack
        };
        let sustain = if law.sustain_shape == 0 {
            law.sustain_db * body
        } else {
            let onset = if ratio >= law.sustain_ratio {
                (ratio / law.sustain_ratio - 1.0).min(1.0)
            } else {
                0.0
            };
            if self.armed && onset > ONSET {
                self.since = 0.0;
                self.armed = false;
            } else if onset < REARM {
                self.armed = true;
            }
            let x = self.since / law.sustain_samples.max(1.0);
            self.since += 1.0;
            law.sustain_db * sustain_curve(law.sustain_shape, x, law.sustain_db)
        };
        self.gain_db = attack + sustain;
        self.gain_db
    }
}

/// ⛔ **The crossover tree for one channel**, as `Wavelyne Multiband` builds its own: cascaded
/// LR4 splits, the lower bands put through the all-passes of the corners they skipped, so the
/// bands sum flat.
#[derive(Clone, Debug, Default)]
struct Split {
    /// The splits, in cascade order.
    splits: [LinkwitzRiley; CROSSOVERS],
    /// The corrections: band 1 at the second corner, band 1 at the third, band 2 at the third.
    correctors: [LinkwitzRiley; CROSSOVERS],
}

impl Split {
    /// A tree at `corners`.
    fn new(corners: [f64; CROSSOVERS], sample_rate: f64) -> Self {
        Self {
            splits: core::array::from_fn(|i| LinkwitzRiley::new(corners[i], SECTIONS, sample_rate)),
            correctors: [
                LinkwitzRiley::new(corners[1], SECTIONS, sample_rate),
                LinkwitzRiley::new(corners[2], SECTIONS, sample_rate),
                LinkwitzRiley::new(corners[2], SECTIONS, sample_rate),
            ],
        }
    }

    /// Move the corners, keeping the state.
    fn retune(&mut self, corners: [f64; CROSSOVERS], sample_rate: f64) {
        for (split, corner) in self.splits.iter_mut().zip(corners) {
            split.set_frequency(corner, sample_rate);
        }
        self.correctors[0].set_frequency(corners[1], sample_rate);
        self.correctors[1].set_frequency(corners[2], sample_rate);
        self.correctors[2].set_frequency(corners[2], sample_rate);
    }

    /// Empty it.
    fn reset(&mut self) {
        for filter in self.splits.iter_mut().chain(self.correctors.iter_mut()) {
            filter.reset();
        }
    }

    /// ⚠ An LR crossover's two halves added back together is an all-pass at its corner.
    fn all_pass(filter: &mut LinkwitzRiley, input: f64) -> f64 {
        let (low, high) = filter.split(input);
        low + high
    }

    /// ⛔ One sample into `bands` bands that sum back to it (in magnitude).
    fn split(&mut self, input: f64, bands: usize) -> [f64; MAX_BANDS] {
        match bands {
            0 | 1 => [input, 0.0, 0.0, 0.0],
            2 => {
                let (low, high) = self.splits[0].split(input);
                [low, high, 0.0, 0.0]
            }
            3 => {
                let (low, rest) = self.splits[0].split(input);
                let (mid, high) = self.splits[1].split(rest);
                let low = Self::all_pass(&mut self.correctors[0], low);
                [low, mid, high, 0.0]
            }
            _ => {
                let (low, rest) = self.splits[0].split(input);
                let (mid_low, rest) = self.splits[1].split(rest);
                let (mid_high, high) = self.splits[2].split(rest);
                let low = Self::all_pass(&mut self.correctors[0], low);
                let low = Self::all_pass(&mut self.correctors[1], low);
                let mid_low = Self::all_pass(&mut self.correctors[2], mid_low);
                [low, mid_low, mid_high, high]
            }
        }
    }
}

/// ⛔ What the spectral engine was last tuned for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SpectralTuning {
    /// An index of [`WINDOWS`].
    size: usize,
    /// One of [`OVERLAPS`].
    overlap: usize,
    /// The rate.
    sample_rate: f64,
    /// The detection curve's low cut.
    low_cut: f64,
    /// Its high cut.
    high_cut: f64,
    /// Its tilt, in dB per octave about 1 kHz.
    tilt_db: f64,
    /// The recovery, in seconds.
    recovery_s: f64,
    /// The recovery's tilt, `-1 ..= 1`.
    recovery_tilt: f64,
}

/// ⛔ What one spectral frame does.
#[derive(Clone, Copy, Debug)]
struct SpectralSettings {
    /// The depth, in dB: + boosts, − cuts.
    depth_db: f64,
    /// `0 ..= 1`.
    sensitivity: f64,
    /// `0 ..= 1`.
    precision: f64,
    /// `0 ..= 1`.
    link: f64,
    /// How much of the depth each channel gets.
    lean: [f64; CHANNELS],
}

/// ⛔⛔ **The spectral engine**: a pair of transforms per window size, and each bin's state.
struct Spectral {
    /// The transforms, a pair per window.
    stfts: [[Stft; CHANNELS]; WINDOWS.len()],
    /// Each bin's slow follower, in dB, per channel.
    slow_db: [Vec<f64>; CHANNELS],
    /// Each bin's gain envelope, `0 ..= 1`, per channel.
    envelope: [Vec<f64>; CHANNELS],
    /// Each bin's rise this frame (then the spread amounts), per channel.
    rise: [Vec<f64>; CHANNELS],
    /// Each bin's amount this frame (and the smoothed power before it), per channel.
    amount: [Vec<f64>; CHANNELS],
    /// The detection curve, per bin.
    weights: Vec<f64>,
    /// Each bin's per-frame recovery.
    decays: Vec<f64>,
    /// The onset function's average, per channel.
    onset_average: [f64; CHANNELS],
    /// The last frame's onset function over its average, in dB.
    onset_db: f64,
    /// A bin follower's step up, per frame.
    rise_step: f64,
    /// And down.
    fall_step: f64,
    /// The onset average's step.
    average_step: f64,
    /// Which window runs.
    size: usize,
    /// What it was tuned for.
    tuned: Option<SpectralTuning>,
}

impl Spectral {
    /// Everything allocated. Off the audio thread.
    fn new() -> Self {
        Self {
            stfts: core::array::from_fn(|size| {
                core::array::from_fn(|_| Stft::with_frame(WINDOWS[size]))
            }),
            slow_db: core::array::from_fn(|_| vec![SPECTRAL_FLOOR_DB; MAX_BINS]),
            envelope: core::array::from_fn(|_| vec![0.0; MAX_BINS]),
            rise: core::array::from_fn(|_| vec![0.0; MAX_BINS]),
            amount: core::array::from_fn(|_| vec![0.0; MAX_BINS]),
            weights: vec![0.0; MAX_BINS],
            decays: vec![0.0; MAX_BINS],
            onset_average: [0.0; CHANNELS],
            onset_db: 0.0,
            rise_step: 1.0,
            fall_step: 1.0,
            average_step: 1.0,
            size: 1,
            tuned: None,
        }
    }

    /// Each bin's state emptied.
    fn clear(&mut self) {
        for channel in 0..CHANNELS {
            self.slow_db[channel].fill(SPECTRAL_FLOOR_DB);
            self.envelope[channel].fill(0.0);
        }
        self.onset_average = [0.0; CHANNELS];
        self.onset_db = 0.0;
    }

    /// Empty everything.
    fn reset(&mut self) {
        for pair in &mut self.stfts {
            for stft in pair.iter_mut() {
                stft.reset();
            }
        }
        self.clear();
    }

    /// The latency of the window chosen.
    const fn latency(size: usize) -> usize {
        WINDOWS[if size < WINDOWS.len() { size } else { 1 }]
    }

    /// ⛔ **Tune it** — a new window or hop starts empty; the curves recomputed only when a
    /// control they read moved. Arithmetic only: the audio thread may call it.
    fn tune(&mut self, tuning: SpectralTuning) {
        if self.tuned == Some(tuning) {
            return;
        }
        let fresh = self
            .tuned
            .is_none_or(|was| was.size != tuning.size || was.overlap != tuning.overlap);
        if fresh {
            for stft in &mut self.stfts[tuning.size] {
                stft.set_overlap(tuning.overlap);
            }
            self.clear();
        }
        self.size = tuning.size;
        let frame = WINDOWS[tuning.size];
        let bins = frame / 2 + 1;
        #[allow(clippy::cast_precision_loss)]
        let hop_s = self.stfts[tuning.size][0].hop() as f64 / tuning.sample_rate.max(1.0);
        self.rise_step = 1.0 - (-hop_s / SPECTRAL_RISE_S).exp();
        self.fall_step = 1.0 - (-hop_s / SPECTRAL_FALL_S).exp();
        self.average_step = 1.0 - (-hop_s / ONSET_AVERAGE_S).exp();
        for bin in 0..bins {
            #[allow(clippy::cast_precision_loss)]
            let hz = bin as f64 * tuning.sample_rate / frame as f64;
            // ⚠ The detection curve's cuts: two second-order sections each, 24 dB/oct.
            let high = (hz / tuning.low_cut.max(1.0)).powi(2);
            let high = high * high / high.mul_add(high, 1.0);
            let low = (hz / tuning.high_cut.max(1.0)).powi(2);
            let low = 1.0 / low.mul_add(low, 1.0);
            let octaves = (hz.max(1.0) / 1_000.0).log2();
            let tilt = level::from_db((tuning.tilt_db * octaves).clamp(-24.0, 24.0));
            self.weights[bin] = high * low * tilt;
            let reach = (octaves / RECOVERY_TILT_OCTAVES).clamp(-1.0, 1.0);
            let recovery = tuning.recovery_s * 4.0_f64.powf(tuning.recovery_tilt * reach);
            self.decays[bin] = if recovery <= 0.0 {
                0.0
            } else {
                (-hop_s / recovery).exp()
            };
        }
        self.tuned = Some(tuning);
    }

    /// ⛔ One sample of each channel in, the (delayed, shaped) pair out, and whether a frame is
    /// due — when it is, the caller calls [`Self::frame`].
    fn exchange(&mut self, inputs: [f64; CHANNELS]) -> ([f64; CHANNELS], bool) {
        let [first, second] = &mut self.stfts[self.size];
        let (a, due) = first.exchange(inputs[0]);
        let (b, _) = second.exchange(inputs[1]);
        ([a, b], due)
    }

    /// ⛔⛔ **One frame** — analysed, its transients found (D10), shaped by real gains on the
    /// bins (D3) and resynthesised.
    #[allow(clippy::too_many_lines)]
    fn frame(&mut self, settings: &SpectralSettings) {
        let frame = WINDOWS[self.size];
        let bins = frame / 2 + 1;
        let [first, second] = &mut self.stfts[self.size];
        if !Stft::analyse_pair(first, second) {
            let _ = first.analyse();
            let _ = second.analyse();
        }
        // ⚠ Each bin's power, smoothed over itself and its neighbours (a noise bin's level
        // jumps several dB frame to frame; three bins together jump less), into `amount`.
        for (channel, stft) in [&*first, &*second].into_iter().enumerate() {
            let spectrum = stft.spectrum();
            for bin in 0..bins {
                let from = bin.saturating_sub(1);
                let to = (bin + 1).min(bins - 1);
                let mut power = 0.0;
                for near in &spectrum[from..=to] {
                    power += near.norm_sqr();
                }
                #[allow(clippy::cast_precision_loss)]
                let count = (to - from + 1) as f64;
                self.amount[channel][bin] = power / count;
            }
        }
        let joined = settings.link >= 1.0;
        let lanes = if joined { 1 } else { CHANNELS };
        let threshold = (1.0 - settings.sensitivity).mul_add(ONSET_RANGE_DB, ONSET_FLOOR_DB);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let spread = ((1.0 - settings.precision) * SPREAD_BINS_AT_1024 * frame as f64 / 1_024.0)
            .round()
            .max(0.0) as usize;
        for lane in 0..lanes {
            // 1. Each bin's rise against its own follower, and the onset function — each bin's
            //    rise weighted by the detection curve and by how much of the sound it holds, so
            //    a near-silent bin's jump does not speak for the frame.
            let mut weighted = 0.0;
            let mut total = 0.0;
            for bin in 0..bins {
                let own = self.amount[lane][bin].sqrt();
                let other = self.amount[1 - lane][bin].sqrt();
                let heard = linked(own, other, settings.link);
                let rise = level::to_db(heard).max(SPECTRAL_FLOOR_DB) - self.slow_db[lane][bin];
                let step = if rise > 0.0 {
                    self.rise_step
                } else {
                    self.fall_step
                };
                self.slow_db[lane][bin] += step * rise;
                self.rise[lane][bin] = rise;
                weighted += self.weights[bin] * heard * rise.max(0.0);
                total += heard;
            }
            // 2. ⛔ D10: a transient FRAME, from the broadband onset function over its average.
            let onset_db = weighted / total.max(1e-12);
            let excess = onset_db - self.onset_average[lane];
            self.onset_average[lane] += self.average_step * excess;
            if lane == 0 {
                self.onset_db = excess;
            }
            let onset = excess > threshold;
            // 3. On it, each bin by its own rise — only where the transient is.
            for bin in 0..bins {
                let rise = self.rise[lane][bin];
                self.rise[lane][bin] = if onset {
                    (self.weights[bin] * (rise - threshold) / FULL_RISE_DB).clamp(0.0, 1.0)
                } else {
                    0.0
                };
            }
            // 4. Precision: each move widened to its neighbours, then held and let go.
            for bin in 0..bins {
                let from = bin.saturating_sub(spread);
                let to = (bin + spread).min(bins - 1);
                let widest = self.rise[lane][from..=to]
                    .iter()
                    .fold(0.0_f64, |most, amount| most.max(*amount));
                let held = widest.max(self.envelope[lane][bin] * self.decays[bin]);
                self.envelope[lane][bin] = if held < 1e-9 { 0.0 } else { held };
            }
        }
        // 5. ⛔ D3: a real gain on each complex bin, the mirror made, and back to time.
        for (channel, stft) in [&mut *first, &mut *second].into_iter().enumerate() {
            let lane = if joined { 0 } else { channel };
            let depth = settings.depth_db * settings.lean[channel];
            let spectrum = stft.spectrum_mut();
            for (bin, held) in spectrum.iter_mut().zip(&self.envelope[lane]).take(bins) {
                if *held > 0.0 {
                    *bin = *bin * level::from_db(depth * held);
                }
            }
            Stft::mirror(spectrum);
        }
        if !Stft::resynthesise_pair(first, second) {
            first.resynthesise();
            second.resynthesise();
        }
    }
}

/// Left and right to mid and side.
fn encode([left, right]: [f64; CHANNELS]) -> [f64; CHANNELS] {
    [(left + right) * 0.5, (left - right) * 0.5]
}

/// Mid and side back to left and right.
fn decode([mid, side]: [f64; CHANNELS]) -> [f64; CHANNELS] {
    [mid + side, mid - side]
}

/// ⛔ How a block lands: the guard and delta.
#[derive(Clone, Copy, Debug)]
struct Landing {
    /// Clip Guard on.
    guard: bool,
    /// An index of [`GUARD_MODES`].
    mode: usize,
    /// Delta on.
    delta: bool,
    /// The ceiling, linear.
    ceiling: f64,
    /// The limiter's release coefficient.
    release: f64,
}

/// What the guard did over a block.
#[derive(Clone, Copy, Debug, Default)]
struct Guarded {
    /// Its deepest reduction, dB.
    reduction_db: f64,
    /// The loudest output, linear.
    peak: f64,
}

/// `Wavelyne Transient Shaper` — the transient shaper.
pub(crate) struct TransientShaper {
    /// Its controls.
    params: Params,
    /// The sidechain high-pass (the wideband detector's).
    sidechain: Sidechain,
    /// ⛔ One detector per band per channel; linked, a band's first serves both.
    lanes: [[ShaperLane; CHANNELS]; MAX_BANDS],
    /// The crossover tree, per channel.
    split: [Split; CHANNELS],
    /// What the tree was tuned for.
    corners: Option<([f64; CROSSOVERS], f64)>,
    /// How many bands ran last.
    last_bands: usize,
    /// The spectral engine.
    spectral: Spectral,
    /// The dry path, delayed by the spectral window.
    dry: [DryPath; CHANNELS],
    /// Output, smoothed.
    output: Smoothed,
    /// Dry/wet, smoothed. ⚠ At rest it is the control exactly.
    mix: Smoothed,
    /// The guard limiter's gain.
    guard_gain: f64,
    /// Which mode ran last.
    last_mode: usize,
    /// The readings of the last block.
    shown: [f32; READINGS],
    /// The output's peak since the last reset.
    held_peak: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl TransientShaper {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            sidechain: Sidechain::default(),
            lanes: [[ShaperLane::new(48_000.0); CHANNELS]; MAX_BANDS],
            split: core::array::from_fn(|_| Split::default()),
            corners: None,
            last_bands: 1,
            spectral: Spectral::new(),
            dry: core::array::from_fn(|_| DryPath::default()),
            output: Smoothed::glide(1.0),
            mix: Smoothed::glide(1.0),
            guard_gain: 1.0,
            last_mode: 0,
            shown: [0.0; READINGS],
            held_peak: 0.0,
            sample_rate: 48_000.0,
        }
    }

    /// The crossovers, kept in order.
    fn corners(&self) -> [f64; CROSSOVERS] {
        let first = self.params.get(CROSSOVER_1);
        let second = self.params.get(CROSSOVER_1 + 1).max(first * MIN_SPREAD);
        let third = self.params.get(CROSSOVER_1 + 2).max(second * MIN_SPREAD);
        [first, second, third]
    }

    /// How many bands.
    fn bands(&self) -> usize {
        self.params.index_at(BANDS).clamp(1, MAX_BANDS)
    }

    /// ⛔ Band `band` of `bands`'s law. ⚠ One band is the old device's, exactly.
    fn law(&self, band: usize, bands: usize, sample_rate: f64) -> ShapeLaw {
        let split = bands > 1;
        // ⚠ The lower bands' times run longer, the higher shorter.
        #[allow(clippy::cast_precision_loss)]
        let scale = if split {
            BAND_TIME_SPREAD.powf(1.0 - 2.0 * band as f64 / (bands - 1) as f64)
        } else {
            1.0
        };
        let times = |index: usize| {
            let seconds = self.params.get(index) / 1_000.0;
            if split {
                seconds * scale
            } else {
                seconds
            }
        };
        let attack_offset = if split {
            self.params.get(BAND_ATTACK + band)
        } else {
            0.0
        };
        let sensitivity = if split {
            self.params.get(ATTACK_SENSITIVITY) * self.params.get(BAND_SENSITIVITY + band) / 100.0
        } else {
            self.params.get(ATTACK_SENSITIVITY)
        };
        let attack_time = times(ATTACK_TIME);
        ShapeLaw {
            attack_db: if split {
                self.params.get(ATTACK) + attack_offset
            } else {
                self.params.get(ATTACK)
            },
            sustain_db: self.params.get(SUSTAIN),
            attack_ratio: sensitivity_ratio(sensitivity),
            sustain_ratio: sensitivity_ratio(self.params.get(SUSTAIN_SENSITIVITY)),
            attack_shape: self
                .params
                .index_at(ATTACK_SHAPE)
                .min(ATTACK_SHAPES.len() - 1),
            sustain_shape: self
                .params
                .index_at(SUSTAIN_SHAPE)
                .min(SUSTAIN_SHAPES.len() - 1),
            sharp_fall: pole(attack_time / 5.0, sample_rate),
            ramp_step: 1.0 / (attack_time * sample_rate).max(1.0),
            soft_rise: pole(attack_time / 8.0, sample_rate),
            soft_fall: pole(attack_time / 2.0, sample_rate),
            sustain_samples: times(SUSTAIN_TIME) * sample_rate,
            active: !split || self.params.on(BAND_ACTIVE + band),
            detection: if self.params.index_at(DETECT) == 0 {
                Detection::Peak
            } else {
                Detection::Rms
            },
            fast_s: times(FAST_TIME),
            slow_s: times(SLOW_TIME),
        }
    }

    /// ⛔ How much of the gain each channel takes, from the Stereo Lean.
    fn lean(&self) -> [f64; CHANNELS] {
        let lean = self.params.get(STEREO_LEAN) / 100.0;
        [(1.0 - lean).min(1.0), (1.0 + lean).min(1.0)]
    }

    /// ⛔ The automatic pad, in dB: the largest attack boost taken back off (0 when off).
    fn pad_db(&self) -> f64 {
        if !self.params.on(AUTO_PAD) {
            return 0.0;
        }
        let bands = self.bands();
        let mut most = 0.0_f64;
        for band in 0..bands {
            let law = self.law(band, bands, self.sample_rate);
            if law.active {
                most = most.max(law.attack_db);
            }
        }
        -most
    }

    /// The window chosen.
    fn window(&self) -> usize {
        self.params.index_at(WINDOW_SIZE).min(WINDOWS.len() - 1)
    }

    /// ⛔ **One sample landed**: the old guard on the shaped signal, the mix and the output, delta,
    /// then the new guard after them — the reference's order: mix, output, guard.
    #[allow(clippy::too_many_arguments)]
    fn land(
        &mut self,
        dry: [f64; CHANNELS],
        wet: [f64; CHANNELS],
        mix: f64,
        output: f64,
        landing: &Landing,
        guarded: &mut Guarded,
    ) -> [f64; CHANNELS] {
        let before = landing.guard && landing.mode == 0;
        let mut out = [0.0_f64; CHANNELS];
        for channel in 0..CHANNELS {
            let mut shaped = wet[channel];
            if before {
                // ⚠ Not a limiter, a guard: it stops the shaper from making a sample bigger
                // than full scale — the old device's, where it was.
                shaped = shaped.clamp(-1.0, 1.0);
            }
            let input = dry[channel];
            let mixed = mix.mul_add(shaped - input, input) * output;
            out[channel] = if landing.delta {
                mixed - input * output
            } else {
                mixed
            };
        }
        if landing.guard && !landing.delta {
            match landing.mode {
                1 => {
                    for sample in &mut out {
                        if sample.abs() > landing.ceiling {
                            guarded.reduction_db = guarded
                                .reduction_db
                                .min(level::to_db(landing.ceiling / sample.abs()));
                            *sample = sample.clamp(-landing.ceiling, landing.ceiling);
                        }
                    }
                }
                2 => {
                    let peak = out[0].abs().max(out[1].abs());
                    let needed = if peak > landing.ceiling {
                        landing.ceiling / peak
                    } else {
                        1.0
                    };
                    self.guard_gain = landing
                        .release
                        .mul_add(self.guard_gain - 1.0, 1.0)
                        .min(needed);
                    if self.guard_gain < 1.0 {
                        for sample in &mut out {
                            *sample *= self.guard_gain;
                        }
                        guarded.reduction_db =
                            guarded.reduction_db.min(level::to_db(self.guard_gain));
                    }
                }
                _ => {}
            }
        }
        guarded.peak = guarded.peak.max(out[0].abs()).max(out[1].abs());
        out
    }

    /// ⛔ The envelope mode over one band — the old device's path.
    fn wideband(&mut self, block: &mut Block<'_>, landing: &Landing, guarded: &mut Guarded) {
        let rate = block.context.sample_rate;
        let law = self.law(0, 1, rate);
        for lane in &mut self.lanes[0] {
            lane.hear_through(&law, rate);
        }
        self.sidechain
            .set(self.params.get(SIDECHAIN_HPF), None, rate);
        let link = self.params.get(STEREO_LINK) / 100.0;
        let mid_side = self.params.index_at(CHANNEL_MODE) == 1;
        let lean = self.lean();
        let pad_db = self.pad_db();
        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let output = self.output.advance();
            let mix = self.mix.advance();
            let inputs = [left[index], right[index]];
            let shaped_in = if mid_side { encode(inputs) } else { inputs };
            // ⛔ Linked, like every detector in this module: a transient shaper that moved one
            // side more than the other would smear the image on every hit. ⛔ Filtered per
            // channel, then rectified (CRD9).
            let gains_db = if link >= 1.0 {
                let sensed = self.sidechain.sense(shaped_in);
                let gain_db = self.lanes[0][0].tick(sensed, &law);
                [gain_db * lean[0], gain_db * lean[1]]
            } else {
                let band = self.sidechain.filter(shaped_in);
                let (first, second) = (band[0].abs(), band[1].abs());
                [
                    self.lanes[0][0].tick(linked(first, second, link), &law) * lean[0],
                    self.lanes[0][1].tick(linked(second, first, link), &law) * lean[1],
                ]
            };
            let mut wet = [0.0_f64; CHANNELS];
            for channel in 0..CHANNELS {
                let gain_db = if pad_db == 0.0 {
                    gains_db[channel]
                } else {
                    gains_db[channel] + pad_db
                };
                wet[channel] = shaped_in[channel] * level::from_db(gain_db);
            }
            let wet = if mid_side { decode(wet) } else { wet };
            let out = self.land(inputs, wet, mix, output, landing, guarded);
            left[index] = out[0];
            right[index] = out[1];
        }
        if link >= 1.0 {
            self.lanes[0][1] = self.lanes[0][0];
        }
    }

    /// ⛔ The envelope mode over two to four bands.
    fn multiband(
        &mut self,
        block: &mut Block<'_>,
        bands: usize,
        landing: &Landing,
        guarded: &mut Guarded,
    ) {
        let rate = block.context.sample_rate;
        let corners = self.corners();
        match self.corners {
            Some((was, at)) if at == rate && was == corners => {}
            Some((_, at)) if at == rate => {
                for split in &mut self.split {
                    split.retune(corners, rate);
                }
            }
            _ => {
                for split in &mut self.split {
                    *split = Split::new(corners, rate);
                }
            }
        }
        self.corners = Some((corners, rate));
        if bands != self.last_bands {
            // ⚠ A different tree starts empty rather than with another's state.
            for split in &mut self.split {
                split.reset();
            }
            self.last_bands = bands;
        }
        let laws: [ShapeLaw; MAX_BANDS] = core::array::from_fn(|band| self.law(band, bands, rate));
        for (band, law) in laws.iter().enumerate().take(bands) {
            for lane in &mut self.lanes[band] {
                lane.hear_through(law, rate);
            }
        }
        let link = self.params.get(STEREO_LINK) / 100.0;
        let mid_side = self.params.index_at(CHANNEL_MODE) == 1;
        let lean = self.lean();
        let pad = level::from_db(self.pad_db());
        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let output = self.output.advance();
            let mix = self.mix.advance();
            let inputs = [left[index], right[index]];
            let shaped_in = if mid_side { encode(inputs) } else { inputs };
            let parts = [
                self.split[0].split(shaped_in[0], bands),
                self.split[1].split(shaped_in[1], bands),
            ];
            let mut wet = [0.0_f64; CHANNELS];
            let mut dry = [0.0_f64; CHANNELS];
            for (band, law) in laws.iter().enumerate().take(bands) {
                let part = [parts[0][band], parts[1][band]];
                dry[0] += part[0];
                dry[1] += part[1];
                let gains_db = if !law.active {
                    // ⚠ Off, the band plays on, unshaped.
                    [0.0, 0.0]
                } else if link >= 1.0 {
                    let gain_db = self.lanes[band][0].tick(part[0].abs().max(part[1].abs()), law);
                    [gain_db * lean[0], gain_db * lean[1]]
                } else {
                    let (first, second) = (part[0].abs(), part[1].abs());
                    [
                        self.lanes[band][0].tick(linked(first, second, link), law) * lean[0],
                        self.lanes[band][1].tick(linked(second, first, link), law) * lean[1],
                    ]
                };
                for channel in 0..CHANNELS {
                    wet[channel] += part[channel] * level::from_db(gains_db[channel]) * pad;
                }
            }
            // ⚠ The dry the mix and delta weigh against is the bands summed unshaped — the
            // tree's own all-pass — so a partial mix does not comb at the crossovers.
            let (dry, wet) = if mid_side {
                (decode(dry), decode(wet))
            } else {
                (dry, wet)
            };
            let out = self.land(dry, wet, mix, output, landing, guarded);
            left[index] = out[0];
            right[index] = out[1];
        }
        if link >= 1.0 {
            for pair in &mut self.lanes {
                pair[1] = pair[0];
            }
        }
    }

    /// ⛔ The spectral mode.
    fn spectral(&mut self, block: &mut Block<'_>, landing: &Landing, guarded: &mut Guarded) {
        let size = self.window();
        let rate = self.sample_rate;
        self.spectral.tune(SpectralTuning {
            size,
            overlap: OVERLAPS[self.params.index_at(UPDATE_RATE).min(OVERLAPS.len() - 1)],
            sample_rate: rate,
            low_cut: self.params.get(DETECT_LOW_CUT),
            high_cut: self.params.get(DETECT_HIGH_CUT),
            tilt_db: self.params.get(DETECTOR_TILT),
            recovery_s: self.params.get(ATTACK_TIME) / 1_000.0,
            recovery_tilt: self.params.get(RECOVERY_TILT) / 100.0,
        });
        for path in &mut self.dry {
            path.set_delay(Spectral::latency(size));
        }
        let settings = SpectralSettings {
            depth_db: self.params.get(ATTACK),
            sensitivity: self.params.get(ATTACK_SENSITIVITY) / 100.0,
            precision: self.params.get(PRECISION) / 100.0,
            link: self.params.get(STEREO_LINK) / 100.0,
            lean: self.lean(),
        };
        let mid_side = self.params.index_at(CHANNEL_MODE) == 1;
        let pad = level::from_db(self.pad_db());
        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let output = self.output.advance();
            let mix = self.mix.advance();
            let inputs = [left[index], right[index]];
            let shaped_in = if mid_side { encode(inputs) } else { inputs };
            let (shaped, due) = self.spectral.exchange(shaped_in);
            if due {
                self.spectral.frame(&settings);
            }
            let wet = if mid_side { decode(shaped) } else { shaped };
            let wet = [wet[0] * pad, wet[1] * pad];
            let dry = [self.dry[0].tick(inputs[0]), self.dry[1].tick(inputs[1])];
            let out = self.land(dry, wet, mix, output, landing, guarded);
            left[index] = out[0];
            right[index] = out[1];
        }
    }

    /// The block's readings.
    #[allow(clippy::cast_possible_truncation)]
    fn read_out(&mut self, in_peak: f64, guarded: &Guarded, pad_db: f64) {
        self.held_peak = self.held_peak.max(guarded.peak);
        self.shown[reading::GAIN_DB] = self.lanes[0][0].gain_db as f32;
        self.shown[reading::GUARD_DB] = guarded.reduction_db as f32;
        self.shown[reading::OVER_DB] = if self.params.on(CLIP_GUARD) {
            0.0
        } else {
            level::to_db(guarded.peak).max(0.0) as f32
        };
        self.shown[reading::HELD_PEAK_DB] = level::to_db(self.held_peak) as f32;
        self.shown[reading::IN_PEAK_DB] = level::to_db(in_peak) as f32;
        self.shown[reading::PAD_DB] = pad_db as f32;
        self.shown[reading::ONSET_DB] = self.spectral.onset_db as f32;
    }
}

impl StockDevice for TransientShaper {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.lanes = [[ShaperLane::new(sample_rate); CHANNELS]; MAX_BANDS];
        self.sidechain.set(20.0, None, sample_rate);
        let corners = self.corners();
        self.split = core::array::from_fn(|_| Split::new(corners, sample_rate));
        self.corners = Some((corners, sample_rate));
        for path in &mut self.dry {
            path.prepare(WINDOWS[WINDOWS.len() - 1] + 1);
        }
        self.spectral.reset();
        self.spectral.tuned = None;
        self.output.prepare(sample_rate);
        self.mix.prepare(sample_rate);
        self.guard_gain = 1.0;
        self.held_peak = 0.0;
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(transient_shaper::OUTPUT)));
        self.mix.jump(self.params.get(MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        if self.params.index_at(MODE) == 1 {
            u32::try_from(Spectral::latency(self.window())).unwrap_or(u32::MAX)
        } else {
            0
        }
    }

    fn reset(&mut self) {
        for pair in &mut self.lanes {
            for lane in pair.iter_mut() {
                lane.reset();
            }
        }
        self.sidechain.reset();
        for split in &mut self.split {
            split.reset();
        }
        self.spectral.reset();
        for path in &mut self.dry {
            path.reset();
        }
        self.guard_gain = 1.0;
        self.held_peak = 0.0;
        self.shown = [0.0; READINGS];
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let mode = self.params.index_at(MODE).min(1);
        if mode != self.last_mode {
            // ⚠ An engine coming into use starts empty rather than with what it held.
            if mode == 1 {
                self.spectral.reset();
                for path in &mut self.dry {
                    path.reset();
                }
            } else {
                for pair in &mut self.lanes {
                    for lane in pair.iter_mut() {
                        lane.reset();
                    }
                }
            }
            self.last_mode = mode;
        }
        self.output
            .set(level::from_db(self.params.get(transient_shaper::OUTPUT)));
        self.mix.set(self.params.get(MIX) / 100.0);
        let landing = Landing {
            guard: self.params.on(CLIP_GUARD),
            mode: self.params.index_at(GUARD_MODE).min(GUARD_MODES.len() - 1),
            delta: self.params.on(DELTA),
            ceiling: level::from_db(GUARD_CEILING_DB),
            release: (-1.0 / (GUARD_RELEASE_S * self.sample_rate.max(1.0))).exp(),
        };
        let in_peak = block
            .lanes
            .iter()
            .flat_map(|lane| lane.iter())
            .fold(0.0_f64, |most, sample| most.max(sample.abs()));
        let mut guarded = Guarded::default();
        let bands = self.bands();
        if mode == 1 {
            self.spectral(block, &landing, &mut guarded);
        } else if bands == 1 {
            self.wideband(block, &landing, &mut guarded);
        } else {
            self.multiband(block, bands, &landing, &mut guarded);
        }
        let pad_db = self.pad_db();
        self.read_out(in_peak, &guarded, pad_db);
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.lanes[0][0].gain_db)
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.shown;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Context;
    use crate::registry;
    use crate::testing::{magnitude_at, measure_latency, render, render_stereo, sine, GATE_RATE};

    #[test]
    fn a_transient_shaper_is_level_independent() {
        // ⛔ `Wavelyne Transient Shaper`'s realism gate: gain response varies under 0.3 dB across a
        // ±20 dB input sweep. A compressor with the knobs renamed would fail.
        let spec = registry::find("transient_shaper").expect("in the roster");
        let shaped = |amplitude: f64| {
            let mut device = TransientShaper::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(transient_shaper::ATTACK, 6.0);
            // A burst with a hard onset is what a transient shaper acts on.
            let mut input = vec![0.0; 4_000];
            input.extend(sine(400.0, amplitude, 8_000, GATE_RATE));
            let output = render(&mut device, &input, 128);
            let onset = crate::testing::magnitude_at(&output[4_000..4_400], 400.0, GATE_RATE);
            level::to_db(onset / amplitude)
        };
        let quiet = shaped(level::from_db(-30.0));
        let loud = shaped(level::from_db(-10.0));
        assert!(
            (quiet - loud).abs() < 0.3,
            "the shaping moved {:.3} dB with the level (quiet {quiet:.3}, loud {loud:.3})",
            (quiet - loud).abs()
        );
    }

    fn shaper(settings: &[(usize, f64)]) -> TransientShaper {
        let spec = registry::find("transient_shaper").expect("in the roster");
        let mut device = TransientShaper::new(spec);
        device.prepare(GATE_RATE, 512);
        for (index, value) in settings {
            device.set_param(*index, *value);
        }
        device.settle();
        device
    }

    /// ⛔ **The planted transient**: silence, then a 2.5 kHz hit that decays over 60 ms.
    fn hit(amplitude: f64) -> Vec<f64> {
        hit_at(2_500.0, amplitude)
    }

    /// The same hit at `freq_hz`.
    fn hit_at(freq_hz: f64, amplitude: f64) -> Vec<f64> {
        let mut signal = vec![0.0; 9_600];
        signal.extend((0..24_000).map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let t = n as f64 / GATE_RATE;
            amplitude * (-t / 0.06).exp() * (core::f64::consts::TAU * freq_hz * t).sin()
        }));
        signal
    }

    /// Silence, then a tone that starts hard and holds.
    fn held(freq_hz: f64, amplitude: f64, frames: usize) -> Vec<f64> {
        let mut signal = vec![0.0; 9_600];
        signal.extend(sine(freq_hz, amplitude, frames, GATE_RATE));
        signal
    }

    /// The peak over `range` of `signal`, in dB.
    fn peak_db(signal: &[f64], range: core::ops::Range<usize>) -> f64 {
        level::to_db(signal[range].iter().fold(0.0_f64, |w, s| w.max(s.abs())))
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("transient_shaper").expect("in the roster");
        assert_eq!(spec.params.len(), COUNT);
        for (index, id) in [
            (MODE, "mode"),
            (ATTACK_SHAPE, "attack_shape"),
            (ATTACK_TIME, "attack_time"),
            (SUSTAIN_SHAPE, "sustain_shape"),
            (SUSTAIN_TIME, "sustain_time"),
            (ATTACK_SENSITIVITY, "attack_sensitivity"),
            (SUSTAIN_SENSITIVITY, "sustain_sensitivity"),
            (GUARD_MODE, "guard_mode"),
            (AUTO_PAD, "auto_pad"),
            (BANDS, "bands"),
            (CROSSOVER_1, "crossover_1"),
            (CROSSOVER_1 + 2, "crossover_3"),
            (BAND_ATTACK, "band1_attack"),
            (BAND_ATTACK + 3, "band4_attack"),
            (BAND_SENSITIVITY, "band1_sensitivity"),
            (BAND_SENSITIVITY + 3, "band4_sensitivity"),
            (BAND_ACTIVE, "band1_active"),
            (BAND_ACTIVE + 3, "band4_active"),
            (PRECISION, "precision"),
            (RECOVERY_TILT, "recovery_tilt"),
            (WINDOW_SIZE, "window_size"),
            (UPDATE_RATE, "update_rate"),
            (DETECT_LOW_CUT, "detect_low_cut"),
            (DETECT_HIGH_CUT, "detect_high_cut"),
            (DETECTOR_TILT, "detector_tilt"),
            (CHANNEL_MODE, "channel_mode"),
            (STEREO_LINK, "stereo_link"),
            (STEREO_LEAN, "stereo_lean"),
            (DELTA, "delta"),
        ] {
            assert_eq!(spec.params[index].id, id, "at {index}");
        }
        assert_eq!(spec.params[ATTACK_SHAPE].choices, ATTACK_SHAPES);
        assert_eq!(spec.params[SUSTAIN_SHAPE].choices, SUSTAIN_SHAPES);
        assert_eq!(spec.params[GUARD_MODE].choices, GUARD_MODES);
        assert_eq!(spec.params[WINDOW_SIZE].choices.len(), WINDOWS.len());
        assert_eq!(spec.params[UPDATE_RATE].choices.len(), OVERLAPS.len());
        // ⚠ Every two-state control is Off then On.
        for index in [AUTO_PAD, DELTA, BAND_ACTIVE, BAND_ACTIVE + 3] {
            assert_eq!(spec.params[index].choices, ["Off", "On"]);
        }
    }

    // ── The old device, kept to the bit ─────────────────────────────────────

    /// ⛔ **The old `Wavelyne Transient Shaper`, exactly as it was** (b52fb990).
    fn legacy(p: &[f64; 9], signal_left: &[f64], signal_right: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let rate = GATE_RATE;
        let mut fast = Follower::new(Detection::Peak, 0.003, 0.003, rate);
        let mut slow = Follower::new(Detection::Peak, 0.12, 0.12, rate);
        let mut sidechain = Sidechain::default();
        sidechain.set(20.0, None, rate);
        let mut output = Smoothed::glide(1.0);
        output.prepare(rate);
        output.jump(level::from_db(p[8]));
        let (mut out_left, mut out_right) = (signal_left.to_vec(), signal_right.to_vec());
        for (left, right) in out_left.chunks_mut(441).zip(out_right.chunks_mut(441)) {
            let (attack, sustain) = (p[0], p[1]);
            let mix = p[7] / 100.0;
            let guard = p[6] >= 1.0;
            let detection = if p[4] < 0.5 {
                Detection::Peak
            } else {
                Detection::Rms
            };
            let (fast_s, slow_s) = (p[2] / 1_000.0, p[3] / 1_000.0);
            fast.set_detection(detection);
            slow.set_detection(detection);
            fast.set_times(fast_s, fast_s, rate);
            slow.set_times(slow_s, slow_s, rate);
            sidechain.set(p[5], None, rate);
            output.set(level::from_db(p[8]));
            for index in 0..left.len() {
                let gain_out = output.advance();
                let inputs = [left[index], right[index]];
                let sensed = sidechain.sense(inputs);
                let f = fast.process(sensed);
                let s = slow.process(sensed);
                let ratio = if s > 1e-9 { f / s } else { 1.0 };
                let transient = (ratio - 1.0).clamp(-1.0, 1.0);
                let body = (1.0 - ratio).clamp(-1.0, 1.0);
                let gain = level::from_db(attack.mul_add(transient, sustain * body));
                for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                    let input = inputs[channel];
                    let mut wet = input * gain;
                    if guard {
                        wet = wet.clamp(-1.0, 1.0);
                    }
                    lane[index] = mix.mul_add(wet - input, input) * gain_out;
                }
            }
        }
        (out_left, out_right)
    }

    #[test]
    fn legacy_settings_render_bit_for_bit_what_the_old_shaper_rendered() {
        // ⛔⛔ **An old project must not change sound on load**: the nine old controls moved, the
        // thirty-six new at their defaults, a stereo programme in host-sized blocks — the old
        // device's samples to the bit.
        let spec = registry::find("transient_shaper").expect("in the roster");
        let defaults: Vec<f64> = spec.params.iter().map(|p| p.default).collect();
        let (left, right) = crate::testing::host_signal(24_000);
        let loud: Vec<f64> = left.iter().map(|s| s * 3.0).collect();
        let cases: [&[(usize, f64)]; 4] = [
            &[],
            &[
                (ATTACK, 9.0),
                (SUSTAIN, -6.0),
                (FAST_TIME, 1.0),
                (SLOW_TIME, 300.0),
            ],
            &[
                (ATTACK, -12.0),
                (SUSTAIN, 12.0),
                (DETECT, 1.0),
                (SIDECHAIN_HPF, 400.0),
            ],
            &[
                (ATTACK, 18.0),
                (CLIP_GUARD, 1.0),
                (MIX, 60.0),
                (OUTPUT, 4.0),
            ],
        ];
        for case in cases {
            for (one, two) in [(&left, &right), (&loud, &right)] {
                let mut values = defaults.clone();
                for (index, value) in case {
                    values[*index] = *value;
                }
                let mut device = shaper(&[]);
                for (index, value) in values.iter().enumerate() {
                    device.set_param(index, *value);
                }
                device.settle();
                let (new_left, new_right) = render_stereo(&mut device, one, two, 441);
                let (old_left, old_right) = legacy(&core::array::from_fn(|i| values[i]), one, two);
                let bits = |s: &[f64]| s.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
                assert_eq!(bits(&new_left), bits(&old_left), "left differs at {case:?}");
                assert_eq!(
                    bits(&new_right),
                    bits(&old_right),
                    "right differs at {case:?}"
                );
            }
        }
    }

    // ── The task's Verify ───────────────────────────────────────────────────

    #[test]
    fn a_planted_transients_peak_is_raised_by_the_set_decibels_in_every_shape_and_band_count() {
        // ⛔ TASK-630's Verify: the hit's peak, +6 dB of attack, comes out 6 dB higher within
        // 0.5 dB — in the three attack shapes that rise at once, over one to four bands. (*Soft*
        // rises over an eighth of the Attack Time by design: its own test.) ⚠ Over bands the
        // reference is the tree unshaped — its all-pass moves a hit's first peak a little, and
        // that is the crossovers, not the shaping.
        let input = hit(0.25);
        for shape in 0..3 {
            for bands in 1..=4 {
                #[allow(clippy::cast_precision_loss)]
                let unshaped = render(&mut shaper(&[(BANDS, bands as f64)]), &input, 441);
                let went_in = peak_db(&unshaped, 9_600..10_560);
                #[allow(clippy::cast_precision_loss)]
                let mut device = shaper(&[
                    (ATTACK, 6.0),
                    (ATTACK_SHAPE, shape as f64),
                    (BANDS, bands as f64),
                ]);
                let out = render(&mut device, &input, 441);
                let raised = peak_db(&out, 9_600..10_560) - went_in;
                assert!(
                    (raised - 6.0).abs() < 0.5,
                    "shape {shape} over {bands} bands raised the hit {raised:.2} dB"
                );
            }
        }
    }

    #[test]
    fn the_soft_attack_rises_over_an_eighth_of_the_attack_time() {
        // ⛔ On a hard onset that holds, *Soft*'s gain is under half way an eighth of the Attack
        // Time in — at 20 ms, 2.5 ms: 1 − e⁻¹ is 63 % — and all the way by half of it.
        let input = held(2_500.0, 0.25, 9_600);
        let mut device = shaper(&[(ATTACK, 6.0), (ATTACK_SHAPE, 3.0), (ATTACK_TIME, 20.0)]);
        let out = render(&mut device, &input, 441);
        let gain = |from: usize| peak_db(&out, from..from + 48) - level::to_db(0.25);
        let early = gain(9_600 + 24);
        let late = gain(9_600 + 480);
        assert!(early < 3.0, "0.5 ms in it was already {early:.2} dB up");
        assert!((late - 6.0).abs() < 0.5, "10 ms in it was {late:.2} dB up");
    }

    // ── Shapes and sensitivities ────────────────────────────────────────────

    fn law(attack_time_s: f64) -> ShapeLaw {
        ShapeLaw {
            attack_db: 6.0,
            sustain_db: 0.0,
            attack_ratio: 1.0,
            sustain_ratio: 1.0,
            attack_shape: 1,
            sustain_shape: 1,
            sharp_fall: pole(attack_time_s / 5.0, GATE_RATE),
            ramp_step: 1.0 / (attack_time_s * GATE_RATE),
            soft_rise: pole(attack_time_s / 8.0, GATE_RATE),
            soft_fall: pole(attack_time_s / 2.0, GATE_RATE),
            sustain_samples: 0.2 * GATE_RATE,
            active: true,
            detection: Detection::Peak,
            fast_s: 0.003,
            slow_s: 0.12,
        }
    }

    #[test]
    fn each_attack_shape_falls_as_it_says() {
        // ⛔ From a full spike with nothing more coming: *Sharp* falls to e⁻¹ over a fifth of the
        // Attack Time, *Ramp* to nothing in a straight line over all of it, *Soft* to e⁻¹ over
        // half of it.
        let law = law(0.02);
        let fall = |shape: usize, samples: usize| {
            let mut envelope = 1.0;
            for _ in 0..samples {
                envelope = attack_step(shape, envelope, 0.0, &law);
            }
            envelope
        };
        let fifth = 192;
        assert!(
            (fall(1, fifth) - (-1.0_f64).exp()).abs() < 0.01,
            "sharp: {}",
            fall(1, fifth)
        );
        assert!(
            (fall(2, 480) - 0.5).abs() < 0.01,
            "ramp half way: {}",
            fall(2, 480)
        );
        assert!(
            fall(2, 960) <= 0.0 + 1e-12,
            "ramp at the end: {}",
            fall(2, 960)
        );
        assert!(
            (fall(3, 480) - (-1.0_f64).exp()).abs() < 0.01,
            "soft: {}",
            fall(3, 480)
        );
        // And each rises at once (or Soft over an eighth of the time).
        assert_eq!(attack_step(1, 0.0, 1.0, &law), 1.0);
        assert_eq!(attack_step(2, 0.0, 1.0, &law), 1.0);
        assert!(attack_step(3, 0.0, 1.0, &law) < 0.01);
    }

    #[test]
    fn each_sustain_shape_returns_as_it_says() {
        // ⛔ *Linear* straight from 1 to 0; *Curve* held longer by a boost, let go sooner by a cut;
        // *Soft* rising over its first quarter, then straight down.
        assert!((sustain_curve(1, 0.0, 6.0) - 1.0).abs() < 1e-12);
        assert!((sustain_curve(1, 0.5, 6.0) - 0.5).abs() < 1e-12);
        assert!(sustain_curve(1, 1.2, 6.0).abs() < 1e-12);
        assert!(sustain_curve(2, 0.5, 12.0) > 0.5, "a boost holds longer");
        assert!(sustain_curve(2, 0.5, -12.0) < 0.5, "a cut lets go sooner");
        assert!((sustain_curve(2, 0.5, 0.0) - 0.5).abs() < 1e-12);
        assert!(sustain_curve(3, 0.0, 6.0).abs() < 1e-12);
        assert!((sustain_curve(3, 0.25, 6.0) - 1.0).abs() < 1e-12);
        assert!((sustain_curve(3, 0.625, 6.0) - 0.5).abs() < 1e-12);
        assert_eq!(sustain_curve(0, 0.3, 6.0), 0.0);
    }

    #[test]
    fn a_linear_sustain_holds_the_tail_up_and_lets_it_back_over_the_sustain_time() {
        // ⛔ +6 dB of sustain, *Linear*, over 200 ms, on a tone that starts hard and holds: 50 ms
        // after the onset ¾ of it (+4.5 dB); 300 ms after, none.
        let input = held(1_000.0, 0.25, 24_000);
        let mut device = shaper(&[(SUSTAIN, 6.0), (SUSTAIN_SHAPE, 1.0), (SUSTAIN_TIME, 200.0)]);
        let out = render(&mut device, &input, 441);
        let gain =
            |ms: usize| peak_db(&out, 9_600 + ms * 48..9_600 + ms * 48 + 96) - level::to_db(0.25);
        assert!((gain(50) - 4.5).abs() < 0.5, "50 ms in: {:.2} dB", gain(50));
        assert!(gain(300).abs() < 0.3, "300 ms in: {:.2} dB", gain(300));
    }

    #[test]
    fn the_attack_sensitivity_chooses_which_rises_count() {
        // ⛔ From a steady tone, a swell of 30 dB over 200 ms against a jump of 30 dB: at 100 %
        // both are attacks; at 0 % only the jump is — level-independent either way.
        let rise = |ramp_s: f64| -> Vec<f64> {
            (0..48_000)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = n as f64 / GATE_RATE;
                    let travel = if ramp_s > 0.0 {
                        ((t - 0.5) / ramp_s).clamp(0.0, 1.0)
                    } else if t >= 0.5 {
                        1.0
                    } else {
                        0.0
                    };
                    0.008
                        * 10.0_f64.powf(1.5 * travel)
                        * (core::f64::consts::TAU * 1_000.0 * t).sin()
                })
                .collect()
        };
        let most_gain = |signal: &[f64], sensitivity: f64| {
            let mut device = shaper(&[(ATTACK, 6.0), (ATTACK_SENSITIVITY, sensitivity)]);
            let out = render(&mut device, signal, 441);
            (24_000..signal.len() - 96)
                .step_by(96)
                .map(|from| peak_db(&out, from..from + 96) - peak_db(signal, from..from + 96))
                .fold(f64::MIN, f64::max)
        };
        let swell = rise(0.2);
        let jump = rise(0.0);
        assert!(most_gain(&swell, 100.0) > 4.0, "every rise counts at 100 %");
        assert!(
            most_gain(&swell, 0.0) < 1.0,
            "a swell counted at 0 %: {:.2}",
            most_gain(&swell, 0.0)
        );
        assert!(
            most_gain(&jump, 0.0) > 5.5,
            "a jump did not count at 0 %: {:.2}",
            most_gain(&jump, 0.0)
        );
        assert!((sensitivity_ratio(100.0) - 1.0).abs() < f64::EPSILON);
        assert!((level::to_db(sensitivity_ratio(0.0)) - 12.0).abs() < 1e-9);
    }

    // ── Bands ───────────────────────────────────────────────────────────────

    #[test]
    fn the_bands_sum_flat() {
        // ⛔ Unshaped, four bands sum back to the input's magnitude at every frequency.
        for freq in [60.0, 120.0, 500.0, 1_000.0, 2_500.0, 5_000.0, 12_000.0] {
            for bands in [2.0, 3.0, 4.0] {
                let tone = sine(freq, 0.5, 24_000, GATE_RATE);
                let mut device = shaper(&[(BANDS, bands)]);
                let out = render(&mut device, &tone, 441);
                let gain = level::to_db(magnitude_at(&out[12_000..], freq, GATE_RATE) / 0.5);
                assert!(
                    gain.abs() < 0.05,
                    "{bands} bands at {freq} Hz: {gain:.3} dB"
                );
            }
        }
    }

    #[test]
    fn each_band_takes_its_own_attack() {
        // ⛔ Two bands split at 1 kHz: the low band's attacks boosted 6 dB, the high band's cut
        // 6 dB — a low hit comes out louder and a high hit quieter: the transient's spectrum
        // shaped, not only its level.
        let low_hit = hit_at(150.0, 0.25);
        // ⚠ 6 kHz, well clear of the 1 kHz crossover: a hit an octave from it rings into the
        // other band as it starts.
        let high_hit = hit_at(6_000.0, 0.25);
        let settings = [
            (BANDS, 2.0),
            (CROSSOVER_1, 1_000.0),
            (BAND_ACTIVE, 1.0),
            (BAND_ATTACK, 6.0),
            (BAND_ATTACK + 1, -6.0),
        ];
        let low_gain = band_gain(&settings, &low_hit, 9_600..12_000);
        let high_gain = band_gain(&settings, &high_hit, 9_600..10_560);
        assert!(low_gain > 4.0, "the low hit moved {low_gain:.2} dB");
        assert!(high_gain < -4.0, "the high hit moved {high_gain:.2} dB");
    }

    /// ⚠ What `settings` (over bands) did to `signal`'s peak over `range`, against the same tree
    /// unshaped — the crossovers' own all-pass moves a hit's first peak, and that is not shaping.
    fn band_gain(settings: &[(usize, f64)], signal: &[f64], range: core::ops::Range<usize>) -> f64 {
        let tree: Vec<(usize, f64)> = settings
            .iter()
            .copied()
            .filter(|(index, _)| *index == BANDS || *index == CROSSOVER_1)
            .collect();
        let unshaped = render(&mut shaper(&tree), signal, 441);
        let shaped = render(&mut shaper(settings), signal, 441);
        peak_db(&shaped, range.clone()) - peak_db(&unshaped, range)
    }

    #[test]
    fn a_band_switched_off_plays_on_unshaped() {
        // ⛔ Two bands at 1 kHz, +6 dB of attack, the high band off: the high hit passes as the
        // tree left it, the low one is raised.
        let settings = [
            (ATTACK, 6.0),
            (BANDS, 2.0),
            (CROSSOVER_1, 1_000.0),
            (BAND_ACTIVE + 1, 0.0),
        ];
        let high_gain = band_gain(&settings, &hit_at(6_000.0, 0.25), 9_600..10_560);
        let low_gain = band_gain(&settings, &hit_at(150.0, 0.25), 9_600..12_000);
        assert!(
            high_gain.abs() < 0.3,
            "the switched-off band moved {high_gain:.2} dB"
        );
        assert!(low_gain > 5.0, "the band still on moved {low_gain:.2} dB");
    }

    // ── The guard and the pad ───────────────────────────────────────────────

    #[test]
    fn the_guard_holds_the_output_under_its_ceiling_after_the_output_gain() {
        // ⛔ The reference's order — mix, output, guard: a hot hit pushed +12 dB and the output
        // +6 dB never passes −0.1 dBFS, clipped or limited, and the reading says how much it took.
        let input = hit(0.9);
        for mode in [1.0, 2.0] {
            let mut device = shaper(&[(ATTACK, 12.0), (OUTPUT, 6.0), (GUARD_MODE, mode)]);
            let out = render(&mut device, &input, 441);
            let peak = out.iter().fold(0.0_f64, |w, s| w.max(s.abs()));
            assert!(
                peak <= level::from_db(-0.1) + 1e-12,
                "mode {mode}: the output reached {peak}"
            );
            assert!(
                peak > level::from_db(-1.0),
                "mode {mode}: the guard took too much ({peak})"
            );
        }
        // The reading: the held peak over the hit's onset, at the ceiling.
        let mut device = shaper(&[(ATTACK, 12.0), (OUTPUT, 6.0), (GUARD_MODE, 2.0)]);
        let _ = render(&mut device, &input[..10_000], 512);
        let mut shown = [0.0_f32; READINGS];
        assert!(device.readings(&mut shown));
        assert!(shown[reading::HELD_PEAK_DB] <= -0.099, "{shown:?}");
    }

    #[test]
    fn with_the_guard_off_the_over_reading_says_how_far_over() {
        let mut device = shaper(&[(ATTACK, 12.0), (OUTPUT, 6.0), (CLIP_GUARD, 0.0)]);
        let _ = render(&mut device, &hit(0.9)[..10_000], 512);
        let mut shown = [0.0_f32; READINGS];
        let _ = device.readings(&mut shown);
        let over = f64::from(shown[reading::HELD_PEAK_DB]);
        assert!(over > 6.0, "the held peak read {over:.2} dBFS");
        assert!((trim_to_full_scale(6.0, over) - (6.0 - over)).abs() < 1e-9);
        assert!(
            (trim_to_full_scale(0.0, -40.0) - 12.0).abs() < 1e-12,
            "held at the range"
        );
    }

    #[test]
    fn the_auto_pad_keeps_the_raised_attack_at_the_level_it_had() {
        // ⛔ +6 dB of attack padded 6 dB, on a tone that starts hard and holds: the onset's peak
        // where it was, the held tone 6 dB down once the attack has passed.
        let input = held(2_500.0, 0.25, 48_000);
        let mut device = shaper(&[(ATTACK, 6.0), (AUTO_PAD, 1.0)]);
        let out = render(&mut device, &input, 441);
        let peak = peak_db(&out, 9_600..10_560) - peak_db(&input, 9_600..10_560);
        let body = peak_db(&out, 50_000..51_000) - peak_db(&input, 50_000..51_000);
        assert!(peak.abs() < 0.5, "the padded peak moved {peak:.2} dB");
        assert!(
            (body - -6.0).abs() < 0.5,
            "the padded body moved {body:.2} dB"
        );
    }

    // ── Stereo ──────────────────────────────────────────────────────────────

    #[test]
    fn the_stereo_link_and_lean_choose_which_side_is_shaped() {
        // ⛔ A hit on the left over a tone on the right, against the same with no hit: the right
        // moves with the left's hit only when the pair is linked.
        let left = hit(0.25);
        let quiet = vec![0.0; left.len()];
        let right: Vec<f64> = sine(500.0, 0.1, left.len(), GATE_RATE);
        let run = |settings: &[(usize, f64)], left: &[f64]| {
            render_stereo(&mut shaper(settings), left, &right, 441)
        };
        let differs = |a: &[f64], b: &[f64]| {
            a.iter()
                .zip(b)
                .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()))
        };
        // Linked: the right takes the left's attack gain.
        let linked_hit = run(&[(ATTACK, 6.0)], &left);
        let linked_none = run(&[(ATTACK, 6.0)], &quiet);
        assert!(
            differs(&linked_hit.1, &linked_none.1) > 0.01,
            "linked, the right ignored the hit"
        );
        // Dual mono: the right is shaped by its own signal alone.
        let apart_hit = run(&[(ATTACK, 6.0), (STEREO_LINK, 0.0)], &left);
        let apart_none = run(&[(ATTACK, 6.0), (STEREO_LINK, 0.0)], &quiet);
        assert!(
            differs(&apart_hit.1, &apart_none.1) < 1e-12,
            "unlinked, the right heard the left"
        );
        let raised = peak_db(&apart_hit.0, 9_600..10_560) - peak_db(&left, 9_600..10_560);
        assert!(
            raised > 5.5,
            "unlinked, the left's hit moved {raised:.2} dB"
        );
        // Leaning all the way right: the left is not shaped at all.
        let leaning = run(&[(ATTACK, 6.0), (STEREO_LEAN, 100.0)], &left);
        assert!(
            differs(&leaning.0, &left) < 1e-12,
            "leaning right, the left was shaped"
        );
    }

    #[test]
    fn mid_side_shapes_the_mid_and_leaves_the_side_to_itself() {
        // ⛔ Unlinked in mid/side, the side is shaped by the side alone: a hit in the mid leaves
        // it as it was without one.
        let mid = hit(0.25);
        let side = sine(700.0, 0.05, mid.len(), GATE_RATE);
        let pair = |mid: &[f64]| -> (Vec<f64>, Vec<f64>) {
            (
                mid.iter().zip(&side).map(|(m, s)| m + s).collect(),
                mid.iter().zip(&side).map(|(m, s)| m - s).collect(),
            )
        };
        let settings = [(ATTACK, 6.0), (CHANNEL_MODE, 1.0), (STEREO_LINK, 0.0)];
        let sides = |mid: &[f64]| {
            let (left, right) = pair(mid);
            let (l, r) = render_stereo(&mut shaper(&settings), &left, &right, 441);
            let out_side: Vec<f64> = l.iter().zip(&r).map(|(a, b)| (a - b) * 0.5).collect();
            let out_mid: Vec<f64> = l.iter().zip(&r).map(|(a, b)| (a + b) * 0.5).collect();
            (out_mid, out_side)
        };
        let (with_mid, with_side) = sides(&mid);
        let (_, alone_side) = sides(&vec![0.0; mid.len()]);
        let worst = with_side
            .iter()
            .zip(&alone_side)
            .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()));
        assert!(
            worst < 1e-9,
            "the side moved {worst:e} with a hit in the mid"
        );
        let mid_gain = peak_db(&with_mid, 9_600..10_560) - peak_db(&mid, 9_600..10_560);
        assert!(mid_gain > 5.0, "the mid's hit moved {mid_gain:.2} dB");
    }

    // ── The spectral mode ───────────────────────────────────────────────────

    /// A steady 200 Hz tone with a hi-hat-like noise burst at 24 000.
    fn tone_and_click(seed: u64) -> (Vec<f64>, Vec<f64>) {
        let frames = 48_000;
        let tone = sine(200.0, 0.3, frames, GATE_RATE);
        let mut rng = crate::rng::stream(seed, "test/spectral-click");
        let mut signal = tone.clone();
        for (n, sample) in signal.iter_mut().enumerate().skip(24_000).take(480) {
            #[allow(clippy::cast_precision_loss)]
            let t = (n - 24_000) as f64 / GATE_RATE;
            *sample += 0.3 * (-t / 0.002).exp() * rng.bipolar();
        }
        (tone, signal)
    }

    /// The click's energy in `out`, delayed by `late`: what is left with the tone taken away.
    fn click_energy(out: &[f64], tone: &[f64], late: usize) -> f64 {
        (24_000..24_480)
            .map(|n| {
                let left = out[n + late] - tone[n];
                left * left
            })
            .sum()
    }

    #[test]
    fn the_spectral_mode_shapes_a_transient_only_where_it_is() {
        // ⛔ spiff-class: a click high in the spectrum over a steady 200 Hz tone. Boosted, the
        // click's energy is raised while the 200 Hz tone through it is untouched; cut, the click
        // is lowered and the tone still untouched.
        let (tone, signal) = tone_and_click(9);
        for (depth, louder) in [(9.0, true), (-9.0, false)] {
            let mut device = shaper(&[(MODE, 1.0), (ATTACK, depth), (PRECISION, 100.0)]);
            let late = device.latency_samples() as usize;
            assert_eq!(late, 512, "the medium window");
            let out = render(&mut device, &signal, 441);
            let around = 23_520 + late..24_480 + late;
            let tone_gain = level::to_db(
                magnitude_at(&out[around], 200.0, GATE_RATE)
                    / magnitude_at(&signal[23_520..24_480], 200.0, GATE_RATE),
            );
            assert!(
                tone_gain.abs() < 0.5,
                "at {depth} dB the steady tone moved {tone_gain:.2} dB through the click"
            );
            let moved =
                10.0 * (click_energy(&out, &tone, late) / click_energy(&signal, &tone, 0)).log10();
            if louder {
                assert!(
                    moved > 3.0,
                    "boosted, the click was raised only {moved:.2} dB"
                );
            } else {
                assert!(
                    moved < -3.0,
                    "cut, the click was lowered only {moved:.2} dB"
                );
            }
        }
    }

    #[test]
    fn the_spectral_detector_curve_keeps_a_click_out_of_its_cut() {
        // ⛔ A hi-hat-like click, its energy high in the spectrum: heard, it is raised; with the
        // detector's high cut at 1 kHz no onset is heard, and nothing moves.
        let (tone, _) = tone_and_click(3);
        let mut rng = crate::rng::stream(3, "test/spectral-hat");
        let noise: Vec<f64> = (0..482).map(|_| rng.bipolar()).collect();
        let mut signal = tone.clone();
        for (n, sample) in signal.iter_mut().enumerate().skip(24_000).take(480) {
            let at = n - 24_000;
            #[allow(clippy::cast_precision_loss)]
            let t = at as f64 / GATE_RATE;
            // ⚠ Twice differenced: +12 dB/oct, the energy above 5 kHz.
            let bright = noise[at + 2] - 2.0 * noise[at + 1] + noise[at];
            *sample += 0.1 * (-t / 0.002).exp() * bright;
        }
        let run = |high_cut: f64| {
            let mut device = shaper(&[
                (MODE, 1.0),
                (ATTACK, 9.0),
                (PRECISION, 100.0),
                (DETECT_HIGH_CUT, high_cut),
            ]);
            let late = device.latency_samples() as usize;
            let out = render(&mut device, &signal, 441);
            10.0 * (click_energy(&out, &tone, late) / click_energy(&signal, &tone, 0)).log10()
        };
        assert!(
            run(20_000.0) > 3.0,
            "heard, the click was raised only {:.2} dB",
            run(20_000.0)
        );
        assert!(
            run(1_000.0).abs() < 1.0,
            "cut out of the detector, it moved {:.2} dB",
            run(1_000.0)
        );
    }

    #[test]
    fn every_window_declares_the_latency_it_measures() {
        for size in [0.0, 1.0, 2.0] {
            for rate in [0.0, 2.0] {
                let mut device = shaper(&[(MODE, 1.0), (WINDOW_SIZE, size), (UPDATE_RATE, rate)]);
                let declared = device.latency_samples() as usize;
                let measured = measure_latency(&mut device, 8_192);
                assert_eq!(Some(declared), measured, "window {size}, rate {rate}");
            }
        }
        assert_eq!(
            shaper(&[]).latency_samples(),
            0,
            "the envelope mode has none"
        );
    }

    #[test]
    fn untouched_the_spectral_mode_passes_the_signal_through() {
        // ⛔ With nothing to shape (no depth) the transform's round trip is the input, delayed.
        let (left, right) = crate::testing::host_signal(16_384);
        let mut device = shaper(&[(MODE, 1.0), (ATTACK, 0.0), (UPDATE_RATE, 1.0)]);
        let late = device.latency_samples() as usize;
        let (l, r) = render_stereo(&mut device, &left, &right, 441);
        let worst = (late + 1_024..left.len())
            .map(|n| {
                (l[n] - left[n - late])
                    .abs()
                    .max((r[n] - right[n - late]).abs())
            })
            .fold(0.0_f64, f64::max);
        assert!(worst < 1e-9, "the round trip missed by {worst:e}");
    }

    #[test]
    fn spectrally_unlinked_each_side_is_shaped_by_its_own_transients() {
        // ⛔ A click on the left only, a steady tone on both: unlinked, the right comes out as it
        // would with no click at all; linked, the click moves the right too.
        let (tone, signal) = tone_and_click(5);
        let run = |link: f64, left: &[f64]| {
            let mut device = shaper(&[
                (MODE, 1.0),
                (ATTACK, 9.0),
                (PRECISION, 0.0),
                (STEREO_LINK, link),
            ]);
            render_stereo(&mut device, left, &tone, 441).1
        };
        let differs = |a: &[f64], b: &[f64]| {
            a.iter()
                .zip(b)
                .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()))
        };
        assert!(
            differs(&run(0.0, &signal), &run(0.0, &tone)) < 1e-12,
            "unlinked, the right heard the left's click"
        );
        assert!(
            differs(&run(100.0, &signal), &run(100.0, &tone)) > 1e-4,
            "linked, the right ignored the left's click"
        );
    }

    #[test]
    fn the_recovery_tilt_gives_the_lows_or_the_highs_the_longer_recovery() {
        let mut spectral = Spectral::new();
        let tune = |spectral: &mut Spectral, tilt: f64| {
            spectral.tune(SpectralTuning {
                size: 2,
                overlap: 4,
                sample_rate: GATE_RATE,
                low_cut: 20.0,
                high_cut: 20_000.0,
                tilt_db: 0.0,
                recovery_s: 0.05,
                recovery_tilt: tilt,
            });
            (spectral.decays[4], spectral.decays[400])
        };
        let (low, high) = tune(&mut spectral, 1.0);
        assert!(
            high > low,
            "tilted up, the highs recover longer ({low} / {high})"
        );
        let (low, high) = tune(&mut spectral, -1.0);
        assert!(
            low > high,
            "tilted down, the lows recover longer ({low} / {high})"
        );
        let (low, high) = tune(&mut spectral, 0.0);
        assert!((low - high).abs() < 1e-12, "untilted, every bin the same");
    }

    #[test]
    fn delta_is_only_what_changed() {
        // ⛔ Delta plus the dry is the shaped signal, sample for sample, in both modes and over
        // bands (where the dry is the tree's own sum).
        let input = hit(0.25);
        for (mode, bands) in [(0.0, 1.0), (1.0, 1.0)] {
            let shaped = render(
                &mut shaper(&[(ATTACK, 6.0), (MODE, mode), (BANDS, bands)]),
                &input,
                441,
            );
            let mut device = shaper(&[(ATTACK, 6.0), (MODE, mode), (BANDS, bands), (DELTA, 1.0)]);
            let late = device.latency_samples() as usize;
            let change = render(&mut device, &input, 441);
            let worst = (late..input.len())
                .map(|n| (change[n] + input[n - late] - shaped[n]).abs())
                .fold(0.0_f64, f64::max);
            assert!(
                worst < 1e-9,
                "mode {mode}: delta and dry missed the shaped by {worst:e}"
            );
        }
        // Over bands, delta nulls against the unshaped tree.
        let unshaped = render(&mut shaper(&[(BANDS, 3.0)]), &input, 441);
        let shaped = render(&mut shaper(&[(ATTACK, 6.0), (BANDS, 3.0)]), &input, 441);
        let change = render(
            &mut shaper(&[(ATTACK, 6.0), (BANDS, 3.0), (DELTA, 1.0)]),
            &input,
            441,
        );
        let worst = (0..input.len())
            .map(|n| (change[n] + unshaped[n] - shaped[n]).abs())
            .fold(0.0_f64, f64::max);
        assert!(worst < 1e-9, "over bands delta missed by {worst:e}");
    }

    #[test]
    fn its_readings_follow_what_it_did() {
        let mut device = shaper(&[(ATTACK, 6.0), (AUTO_PAD, 1.0)]);
        let input = hit(0.25);
        let context = Context {
            sample_rate: GATE_RATE,
            rolling: true,
            ..Context::default()
        };
        let (mut l, mut r) = (input[..10_000].to_vec(), input[..10_000].to_vec());
        for (a, b) in l.chunks_mut(441).zip(r.chunks_mut(441)) {
            device.process(&mut Block {
                lanes: [a, b],
                notes: &[],
                context,
            });
        }
        let mut shown = [0.0_f32; READINGS];
        assert!(device.readings(&mut shown));
        assert!(
            (f64::from(shown[reading::PAD_DB]) - -6.0).abs() < 1e-6,
            "{shown:?}"
        );
        assert!(f64::from(shown[reading::GAIN_DB]) > 5.0, "{shown:?}");
        assert!(device.reduction_db().is_some_and(|db| db > 5.0));
    }
}
