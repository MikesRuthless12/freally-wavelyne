//! ⛔ **The spectral kind's shapes, each a small pure function** — the warps, the band limits,
//! the spectral filter and its masks, the envelope a formant or a vocoder reads, and the lobe a
//! partial is written with.
//!
//! An amount is `−1 ..= 1` throughout (the control's −100 to 100 %); zero is no change for every
//! warp. ⛔ The names are ours (`params::kinds::spectral::WARPS`, `FILTERS`).

use wavelyne_wavetable::state::MASK_POINTS;

use super::fastmath::{exp2, floor, log2};

/// ⛔ The spectral warps, in the selector's order (`params::kinds::spectral::WARPS`).
#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warp {
    Off,
    Shift,
    Stretch,
    HarmonicStretch,
    FormantHold,
    FormantMove,
    Smear,
    Blur,
    Enhance,
    OddEven,
    Partials,
    Tilt,
    Random,
    PhaseScatter,
    TimeSkew,
    Crush,
    Vocode,
    Mask,
}

impl Warp {
    /// Every warp, in the selector's order.
    pub const ALL: [Self; 18] = [
        Self::Off,
        Self::Shift,
        Self::Stretch,
        Self::HarmonicStretch,
        Self::FormantHold,
        Self::FormantMove,
        Self::Smear,
        Self::Blur,
        Self::Enhance,
        Self::OddEven,
        Self::Partials,
        Self::Tilt,
        Self::Random,
        Self::PhaseScatter,
        Self::TimeSkew,
        Self::Crush,
        Self::Vocode,
        Self::Mask,
    ];

    /// The warp at a selector's value; past the end is [`Self::Off`].
    #[must_use]
    pub fn from_value(value: f64) -> Self {
        Self::ALL.get(index(value)).copied().unwrap_or(Self::Off)
    }

    /// ⛔ Whether it moves a partial's frequency (and so works per unison copy).
    #[must_use]
    pub const fn moves_frequency(self) -> bool {
        matches!(self, Self::Shift | Self::Stretch | Self::HarmonicStretch)
    }

    /// ⛔ Whether it listens to another source (the slot's warp source).
    #[must_use]
    pub const fn listens(self) -> bool {
        matches!(self, Self::Vocode | Self::Mask)
    }

    /// ⛔⛔ **Whether it is held** — the owner's choice of 2026-12-07
    /// (`docs/legal/decisions-2026-12-07-m12.md` § 2): Formant Hold and Formant Move moved a
    /// partial by its own spectral envelope's level against the envelope elsewhere, which
    /// Native Instruments' US 8,750,530 B2 may cover until **2032-06-28**. Kept in their places
    /// so a patch saved on one loads; read as [`Self::Off`] until the patent ends, and never
    /// offered on the panel (`wavetable/held.ts`).
    #[must_use]
    pub const fn held(self) -> bool {
        matches!(self, Self::FormantHold | Self::FormantMove)
    }
}

/// ⛔ The spectral filter's shapes, in the selector's order (`params::kinds::spectral::FILTERS`).
#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Off,
    LowPass,
    HighPass,
    BandPass,
    BandReject,
    Peak,
    Comb,
    CombInverted,
    Bands,
    DrawnMask,
    TableMask,
}

impl Filter {
    /// Every shape, in the selector's order.
    pub const ALL: [Self; 11] = [
        Self::Off,
        Self::LowPass,
        Self::HighPass,
        Self::BandPass,
        Self::BandReject,
        Self::Peak,
        Self::Comb,
        Self::CombInverted,
        Self::Bands,
        Self::DrawnMask,
        Self::TableMask,
    ];

    /// The shape at a selector's value; past the end is [`Self::Off`].
    #[must_use]
    pub fn from_value(value: f64) -> Self {
        Self::ALL.get(index(value)).copied().unwrap_or(Self::Off)
    }
}

/// A selector's index, from its value.
#[must_use]
pub fn index(value: f64) -> usize {
    if value.is_finite() && value > 0.0 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = (value + 0.5) as usize;
        index
    } else {
        0
    }
}

/// `3x² − 2x³` on `0 ..= 1`.
#[must_use]
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// ⛔ The band limits' edge, in octaves: a sixth of one from silence to unity.
pub const EDGE_OCTAVES: f64 = 1.0 / 6.0;

/// ⛔ **The band limits** at `log2f` (the frequency's `log2`): unity between the two cuts, down to
/// silence a sixth of an octave outside each. A cut at its end of the range (`None`) is open.
#[must_use]
pub fn band(log2f: f64, low: Option<f64>, high: Option<f64>) -> f64 {
    let mut gain = 1.0;
    if let Some(low) = low {
        gain *= smooth((log2f - low) / EDGE_OCTAVES + 1.0);
    }
    if let Some(high) = high {
        gain *= 1.0 - smooth((log2f - high) / EDGE_OCTAVES);
    }
    gain
}

/// ⛔ How many octaves the drawn and table masks span, centred on the cutoff.
pub const MASK_OCTAVES: f64 = 10.0;

/// ⛔ A mask's gain `x` octaves from the cutoff: its points spread over [`MASK_OCTAVES`], read
/// between, held past its ends.
#[must_use]
pub fn mask_at(points: &[f32; MASK_POINTS], x: f64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let last = (MASK_POINTS - 1) as f64;
    let at = ((x / MASK_OCTAVES + 0.5) * last).clamp(0.0, last);
    let whole = floor(at);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let first = whole as usize;
    let second = (first + 1).min(MASK_POINTS - 1);
    let mix = at - whole;
    let (a, b) = (f64::from(points[first]), f64::from(points[second]));
    (b - a) * mix + a
}

/// ⛔⛔ **The spectral filter's gain** `x` octaves from the cutoff (`x = log2(f / cutoff)`).
/// `width` (`0 ..= 1`) sets each shape's span; `drawn` is the oscillator's drawn mask (none:
/// everything passes), `table` the table's.
#[must_use]
pub fn filter(
    shape: Filter,
    x: f64,
    width: f64,
    drawn: Option<&[f32; MASK_POINTS]>,
    table: &[f32; MASK_POINTS],
) -> f64 {
    let width = width.clamp(0.0, 1.0);
    // The slope or band, in octaves: a tenth of one to three.
    let span = 0.1 + 2.9 * width;
    let bump = || {
        let reach = 0.5 * span;
        let t = (x.abs() / reach).min(1.0);
        0.5 + 0.5 * (core::f64::consts::PI * t).cos()
    };
    match shape {
        Filter::Off => 1.0,
        Filter::LowPass => 1.0 - smooth(x / span),
        Filter::HighPass => smooth(x / span + 1.0),
        Filter::BandPass => bump(),
        Filter::BandReject => 1.0 - bump(),
        Filter::Peak => 1.0 + 3.0 * bump(),
        Filter::Comb | Filter::CombInverted => {
            // ⚠ Teeth at every multiple of the cutoff, sharper as the width narrows.
            let ratio = exp2(x);
            let tooth = 0.5 + 0.5 * (core::f64::consts::TAU * ratio).cos();
            let sharp = 1.0 + 15.0 * (1.0 - width);
            let comb = exp2(sharp * log2(tooth.max(1e-12)));
            if shape == Filter::Comb {
                comb
            } else {
                1.0 - comb
            }
        }
        Filter::Bands => {
            // Alternate bands `span` octaves wide, the first passing from the cutoff up.
            let phase = (x / span) - floor(x / span);
            let wave = 0.5 + 0.5 * (core::f64::consts::TAU * (phase - 0.25)).sin();
            smooth(4.0 * wave - 1.5)
        }
        Filter::DrawnMask => drawn.map_or(1.0, |points| mask_at(points, x)),
        Filter::TableMask => mask_at(table, x),
    }
}

/// ⛔ **Shift**: every partial moved by the same number of hertz, up to 2 kHz either way — what
/// makes a harmonic sound inharmonic.
#[must_use]
pub fn shift(f: f64, amount: f64) -> f64 {
    let a = amount.clamp(-1.0, 1.0);
    f + 2_000.0 * a * a.abs()
}

/// ⛔ The stretch's exponent at `amount`: `2/3 ..= 3/2`.
#[must_use]
pub fn stretch_power(amount: f64) -> f64 {
    exp2(0.585 * amount.clamp(-1.0, 1.0))
}

/// ⛔ **Stretch**: the fundamental kept, every partial `f0 · (f / f0)^s` — the stiff-string
/// stretch, inharmonic.
#[must_use]
pub fn stretch(f: f64, f0: f64, amount: f64) -> f64 {
    stretch_by(f, f0, stretch_power(amount))
}

/// [`stretch`] by its exponent, worked out once a frame.
#[inline]
#[must_use]
pub fn stretch_by(f: f64, f0: f64, power: f64) -> f64 {
    if f <= 0.0 || f0 <= 0.0 {
        return f;
    }
    f0 * exp2(power * log2(f / f0))
}

/// ⛔ **Harmonic Stretch**: harmonic `n` moved to harmonic `round(n^s)`, so the sound stays
/// harmonic while its colour spreads or gathers; what lies between harmonics keeps its offset.
#[must_use]
pub fn harmonic_stretch(f: f64, f0: f64, amount: f64) -> f64 {
    harmonic_stretch_by(f, f0, stretch_power(amount))
}

/// [`harmonic_stretch`] by its exponent, worked out once a frame.
#[inline]
#[must_use]
pub fn harmonic_stretch_by(f: f64, f0: f64, power: f64) -> f64 {
    if f <= 0.0 || f0 <= 0.0 {
        return f;
    }
    let n = f / f0;
    let whole = floor(n + 0.5).max(1.0);
    let offset = n - whole;
    let moved = floor(exp2(power * log2(whole)) + 0.5).max(1.0);
    f0 * (moved + offset)
}

/// The nearest harmonic number to `h`, at least 1.
fn harmonic(h: f64) -> f64 {
    floor(h + 0.5).max(1.0)
}

/// ⛔ **Odd/Even**: up to 100 % the even harmonics go; down to −100 % the odd ones above the
/// fundamental.
#[must_use]
pub fn odd_even(h: f64, amount: f64) -> f64 {
    let a = amount.clamp(-1.0, 1.0);
    let n = harmonic(h);
    let even = floor(n * 0.5) * 2.0 == n;
    if a >= 0.0 {
        if even {
            1.0 - a
        } else {
            1.0
        }
    } else if !even && n > 1.0 {
        1.0 + a
    } else {
        1.0
    }
}

/// ⛔ **Partials**: only the first `N` harmonics, `N` from 1,024 at 0 down to 1 at ±100 %, the
/// last one faded by its fraction.
#[must_use]
pub fn partials(h: f64, amount: f64) -> f64 {
    let count = exp2((1.0 - amount.abs().min(1.0)) * 10.0);
    (count + 1.0 - h).clamp(0.0, 1.0)
}

/// ⛔ **Tilt**: ±12 dB an octave from the fundamental up — a cut as deep as it goes, a lift held
/// to +24 dB.
#[must_use]
pub fn tilt(h: f64, amount: f64) -> f64 {
    exp2((2.0 * amount.clamp(-1.0, 1.0) * log2(h.max(1.0))).clamp(-24.0, 4.0))
}

/// A seeded draw `0 ..< 1` for harmonic `n` (SplitMix64).
fn draw(seed: u64, n: u64) -> f64 {
    let mut z = seed ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    #[allow(clippy::cast_precision_loss)]
    let unit = (z >> 11) as f64 / (1_u64 << 53) as f64;
    unit
}

/// ⛔ **Random**: each harmonic its own seeded level, down by as much as the amount — the same
/// harmonic the same draw for the whole note, a new set each note.
#[must_use]
pub fn random(h: f64, amount: f64, seed: u64) -> f64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = harmonic(h) as u64;
    1.0 - amount.abs().min(1.0) * draw(seed, n)
}

/// ⛔ A seeded phase, in radians, for a partial with no phase of its own.
#[must_use]
pub fn seeded_phase(seed: u64, n: u64) -> f64 {
    core::f64::consts::TAU * draw(seed ^ 0x5EED, n)
}

/// ⛔ A seeded draw `0 ..< 1`, the `n`th from `seed`.
#[must_use]
pub fn seeded_unit(seed: u64, n: u64) -> f64 {
    draw(seed ^ 0x000F_F5E7, n)
}

/// ⛔ **Phase Scatter**: a phase that grows with the square of the harmonic, so the partials no
/// longer peak together — a click spread into a chirp, a waveform's shape changed, its
/// spectrum not.
#[must_use]
pub fn scatter(h: f64, amount: f64) -> f64 {
    amount.clamp(-1.0, 1.0) * core::f64::consts::PI * h * h / 16.0
}

/// ⛔ **Crush**: levels rounded to steps of up to 24 dB, and anything more than 90 dB (at 0)
/// to 0 dB (at 100 %) under the frame's loudest dropped. `magnitude` against `peak`.
#[must_use]
pub fn crush(magnitude: f64, peak: f64, amount: f64) -> f64 {
    let a = amount.abs().min(1.0);
    if a <= 0.0 || magnitude <= 0.0 || peak <= 0.0 {
        return magnitude;
    }
    let below = 20.0 * log2(magnitude / peak) / core::f64::consts::LOG2_10;
    if below < -90.0 * (1.0 - a) - 1e-9 {
        return 0.0;
    }
    let step = 1.0 + 23.0 * a;
    let rounded = floor(below / step + 0.5) * step;
    peak * exp2(rounded * core::f64::consts::LOG2_10 / 20.0)
}

/// ⛔ **Enhance**: a partial raised by how far it stands over the envelope (positive), or pulled
/// toward it (negative) — up to the square of its prominence, held to ±24 dB.
#[must_use]
pub fn enhance(log2_magnitude: f64, log2_envelope: f64, amount: f64) -> f64 {
    let a = amount.clamp(-1.0, 1.0);
    exp2((a * (log2_magnitude - log2_envelope)).clamp(-4.0, 4.0))
}

/// ⛔ Smear's one-pole coefficient a hop of `hop` samples at `rate`: a time constant from nothing
/// at 0 to two seconds at ±100 %.
#[must_use]
pub fn smear_coefficient(amount: f64, hop: usize, rate: f64) -> f64 {
    let a = amount.abs().min(1.0);
    let seconds = 2.0 * a * a;
    if seconds <= 0.0 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let hop = hop as f64;
    (-hop / (seconds * rate.max(1.0))).exp()
}

/// ⛔ Blur's reach, in bins or harmonics either side: 0 to 24.
#[must_use]
pub fn blur_reach(amount: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let reach = (24.0 * amount.abs().min(1.0) + 0.5) as usize;
    reach
}

// ── The envelope ───────────────────────────────────────────────────────────────────────

/// Bands in an envelope: sixths of an octave from 20 Hz, up past 30 kHz.
pub const BANDS: usize = 64;
/// The envelope's lowest band, in hertz.
const BAND_FLOOR_HZ: f64 = 20.0;
/// An envelope with nothing in it reads this (in `log2` amplitude).
const SILENT: f64 = -30.0;

/// ⛔ **A spectral envelope**: the loudest partial in each sixth of an octave, in `log2`
/// amplitude, gaps filled across and smoothed — what a formant warp moves, and what a vocoder
/// takes from one sound and gives another.
#[derive(Clone, Copy, Debug)]
pub struct Envelope {
    /// Each band's level, `log2` amplitude.
    bands: [f64; BANDS],
    /// Each band's loudest partial, while it is built.
    peaks: [f64; BANDS],
}

impl Default for Envelope {
    fn default() -> Self {
        Self {
            bands: [SILENT; BANDS],
            peaks: [0.0; BANDS],
        }
    }
}

impl Envelope {
    /// Start a new envelope.
    pub fn clear(&mut self) {
        self.peaks = [0.0; BANDS];
    }

    /// Add a partial at `hz` of amplitude `amplitude`.
    #[inline]
    pub fn add(&mut self, hz: f64, amplitude: f64) {
        if hz.is_nan() || hz < BAND_FLOOR_HZ || amplitude.is_nan() || amplitude <= 0.0 {
            return;
        }
        let at = 6.0 * log2(hz / BAND_FLOOR_HZ) + 0.5;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let band = at as usize;
        if let Some(peak) = self.peaks.get_mut(band) {
            if amplitude > *peak {
                *peak = amplitude;
            }
        }
    }

    /// ⛔ Finish it: each band's level, the empty ones filled between their neighbours, smoothed.
    pub fn finish(&mut self) {
        let mut previous: Option<usize> = None;
        for band in 0..BANDS {
            if self.peaks[band] > 0.0 {
                let level = log2(self.peaks[band]);
                self.bands[band] = level;
                match previous {
                    Some(from) if band > from + 1 => {
                        let start = self.bands[from];
                        #[allow(clippy::cast_precision_loss)]
                        let span = (band - from) as f64;
                        for gap in from + 1..band {
                            #[allow(clippy::cast_precision_loss)]
                            let along = (gap - from) as f64 / span;
                            self.bands[gap] = (level - start) * along + start;
                        }
                    }
                    None => self.bands[..band].fill(level),
                    _ => {}
                }
                previous = Some(band);
            }
        }
        match previous {
            Some(last) => {
                let level = self.bands[last];
                self.bands[last + 1..].fill(level);
            }
            None => self.bands = [SILENT; BANDS],
        }
        for _ in 0..2 {
            let mut smoothed = self.bands;
            for (slot, three) in smoothed[1..BANDS - 1].iter_mut().zip(self.bands.windows(3)) {
                *slot = 0.25 * three[0] + 0.5 * three[1] + 0.25 * three[2];
            }
            self.bands = smoothed;
        }
    }

    /// ⛔ The envelope at `hz`, `log2` amplitude.
    #[inline]
    #[must_use]
    pub fn log2_at(&self, hz: f64) -> f64 {
        if hz.is_nan() || hz <= 0.0 {
            return self.bands[0];
        }
        #[allow(clippy::cast_precision_loss)]
        let top = (BANDS - 1) as f64;
        let at = (6.0 * log2(hz / BAND_FLOOR_HZ)).clamp(0.0, top);
        let whole = floor(at);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let first = whole as usize;
        let second = (first + 1).min(BANDS - 1);
        let mix = at - whole;
        (self.bands[second] - self.bands[first]) * mix + self.bands[first]
    }
}

// ── A region moved by a fraction of a bin ──────────────────────────────────────────────

/// ⛔ The four-point Lagrange weights for points at −1, 0, 1 and 2, read at `x` (`0 ..= 1`).
#[inline]
#[must_use]
pub fn lagrange(x: f64) -> [f64; 4] {
    [
        -x * (x - 1.0) * (x - 2.0) / 6.0,
        (x + 1.0) * (x - 1.0) * (x - 2.0) / 2.0,
        -(x + 1.0) * x * (x - 2.0) / 2.0,
        (x + 1.0) * x * (x - 1.0) / 6.0,
    ]
}

/// Steps a bin in [`ShiftGains`].
const SHIFT_STEPS: usize = 64;

/// ⛔⛔ **What reading a lobe between its bins costs its level, given back.**
///
/// ▶ A region moved by a fraction `x` of a bin is read between the analysis's bins. In time, that
/// read multiplies the frame by `M(θ) = Σ cⱼ·e^(−iθ(j − x))` across it (`θ` from −π at its start
/// to π at its end): exact at the middle, falling toward the edges — so after the overlap-add of
/// Hann-squared frames the partial comes out quieter, by up to 0.9 dB for a straight line between
/// two bins at half way. The loss is the Hann-squared mean of `M`, the same for every frame at a
/// given `x`, so it is tabled once here and divided back out. At a whole bin nothing moves and
/// nothing is given back (exactly 1).
#[derive(Clone, Debug)]
pub struct ShiftGains {
    /// The four-point read's level kept, [`SHIFT_STEPS`] a bin.
    cubic: [f64; SHIFT_STEPS + 1],
    /// The straight line's.
    linear: [f64; SHIFT_STEPS + 1],
}

impl ShiftGains {
    /// Work the tables out.
    fn new() -> Self {
        const POINTS: usize = 512;
        let mut cubic = [1.0; SHIFT_STEPS + 1];
        let mut linear = [1.0; SHIFT_STEPS + 1];
        for step in 1..SHIFT_STEPS {
            #[allow(clippy::cast_precision_loss)]
            let x = step as f64 / SHIFT_STEPS as f64;
            let weights = lagrange(x);
            let (mut sum, mut cubic_re, mut cubic_im, mut line_re, mut line_im) =
                (0.0, 0.0, 0.0, 0.0, 0.0);
            for point in 0..POINTS {
                #[allow(clippy::cast_precision_loss)]
                let theta = core::f64::consts::TAU * (point as f64 + 0.5) / POINTS as f64
                    - core::f64::consts::PI;
                let w = (0.5 * theta).cos().powi(4);
                sum += w;
                for (j, c) in weights.iter().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let d = j as f64 - 1.0 - x;
                    cubic_re += w * c * (theta * d).cos();
                    cubic_im -= w * c * (theta * d).sin();
                }
                for (d, c) in [(-x, 1.0 - x), (1.0 - x, x)] {
                    line_re += w * c * (theta * d).cos();
                    line_im -= w * c * (theta * d).sin();
                }
            }
            cubic[step] = cubic_re.hypot(cubic_im) / sum;
            linear[step] = line_re.hypot(line_im) / sum;
        }
        Self { cubic, linear }
    }

    /// Read a table at `x`.
    fn read(table: &[f64; SHIFT_STEPS + 1], x: f64) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let at = x.clamp(0.0, 1.0) * SHIFT_STEPS as f64;
        let whole = floor(at);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let first = (whole as usize).min(SHIFT_STEPS);
        let second = (first + 1).min(SHIFT_STEPS);
        (table[second] - table[first]) * (at - whole) + table[first]
    }

    /// ⛔ The gain that gives back the four-point read's loss at `x`.
    #[inline]
    #[must_use]
    pub fn cubic(&self, x: f64) -> f64 {
        1.0 / Self::read(&self.cubic, x)
    }

    /// ⛔ The gain that gives back the straight line's loss at `x`.
    #[inline]
    #[must_use]
    pub fn linear(&self, x: f64) -> f64 {
        1.0 / Self::read(&self.linear, x)
    }
}

/// ⛔ The tables, worked out the first time any kind needs them. ⚠ Built in `prepare` (off the
/// audio thread) by [`SpectralKind`](super::SpectralKind) before a frame can read them.
#[must_use]
pub fn shift_gains() -> &'static ShiftGains {
    static GAINS: std::sync::OnceLock<ShiftGains> = std::sync::OnceLock::new();
    GAINS.get_or_init(ShiftGains::new)
}

// ── The lobe ───────────────────────────────────────────────────────────────────────────

/// ⛔ How far a partial's lobe reaches either side of it, in bins.
pub const REACH: usize = 4;
/// The lobe's table steps a bin.
const STEPS: usize = 64;

/// The four-term Blackman–Harris coefficients.
const BLACKMAN_HARRIS: [f64; 4] = [0.358_75, 0.488_29, 0.141_28, 0.011_68];

/// ⛔ The periodic Blackman–Harris window, `n` of `size` — its peak at the frame's middle.
#[must_use]
pub fn blackman_harris(n: usize, size: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let t = core::f64::consts::TAU * n as f64 / size as f64;
    let [a0, a1, a2, a3] = BLACKMAN_HARRIS;
    a0 - a1 * t.cos() + a2 * (2.0 * t).cos() - a3 * (3.0 * t).cos()
}

/// ⛔⛔ **A partial's lobe**: the transform of the zero-phase Blackman–Harris window, tabulated
/// to [`REACH`] bins either side. A sinusoid written into a frame's bins as this lobe comes out
/// of the inverse transform as that window times the sinusoid — exactly, to the window's −92 dB
/// sidelobes, which is where the lobe is cut.
#[derive(Clone, Debug)]
pub struct Kernel {
    /// The lobe from 0 to `REACH + 1` bins, [`STEPS`] a bin.
    table: Vec<f64>,
}

impl Kernel {
    /// ⛔ The lobe for frames of `size` points. Off the audio thread.
    #[must_use]
    pub fn new(size: usize) -> Self {
        #[allow(clippy::cast_precision_loss)]
        let n = size as f64;
        // Σ_{m=−M..M} cos(2πym/N), M = N/2 − 1.
        let dirichlet = |y: f64| -> f64 {
            let s = (core::f64::consts::PI * y / n).sin();
            if s.abs() < 1e-12 {
                n - 1.0
            } else {
                (core::f64::consts::PI * y * (n - 1.0) / n).sin() / s
            }
        };
        let [a0, a1, a2, a3] = BLACKMAN_HARRIS;
        // The one sample the symmetric sum misses: m = −N/2, where the window is at its least.
        let edge = a0 - a1 + a2 - a3;
        let table = (0..=(REACH + 1) * STEPS)
            .map(|step| {
                #[allow(clippy::cast_precision_loss)]
                let x = step as f64 / STEPS as f64;
                a0 * dirichlet(x)
                    + 0.5 * a1 * (dirichlet(x - 1.0) + dirichlet(x + 1.0))
                    + 0.5 * a2 * (dirichlet(x - 2.0) + dirichlet(x + 2.0))
                    + 0.5 * a3 * (dirichlet(x - 3.0) + dirichlet(x + 3.0))
                    + edge * (core::f64::consts::PI * x).cos()
            })
            .collect();
        Self { table }
    }

    /// ⛔ The lobe `x` bins from its centre.
    #[inline]
    #[must_use]
    pub fn at(&self, x: f64) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let at = x.abs() * STEPS as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = at as usize;
        let mix = at - floor(at);
        match (self.table.get(whole), self.table.get(whole + 1)) {
            (Some(a), Some(b)) => (b - a) * mix + a,
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_wavetable::params::kinds::spectral::{FILTERS, WARPS};

    #[test]
    fn the_enums_are_the_selectors_word_for_word() {
        assert_eq!(Warp::ALL.len(), WARPS.len());
        assert_eq!(Filter::ALL.len(), FILTERS.len());
        assert_eq!(Warp::from_value(16.0), Warp::Vocode);
        assert_eq!(Warp::from_value(99.0), Warp::Off);
        assert_eq!(Filter::from_value(9.0), Filter::DrawnMask);
        assert_eq!(Filter::from_value(f64::NAN), Filter::Off);
        assert!(Warp::Stretch.moves_frequency() && !Warp::Tilt.moves_frequency());
        assert!(Warp::Mask.listens() && !Warp::Smear.listens());
    }

    #[test]
    fn every_warp_is_nothing_at_zero() {
        for h in [1.0, 2.0, 3.0, 7.0, 64.0, 300.0] {
            let f = 220.0 * h;
            assert_eq!(shift(f, 0.0), f);
            assert!((stretch(f, 220.0, 0.0) - f).abs() < 1e-6 * f);
            assert!((harmonic_stretch(f, 220.0, 0.0) - f).abs() < 1e-6 * f);
            assert_eq!(odd_even(h, 0.0), 1.0);
            assert_eq!(partials(h, 0.0), 1.0);
            assert!((tilt(h, 0.0) - 1.0).abs() < 1e-12);
            assert_eq!(random(h, 0.0, 7), 1.0);
            assert_eq!(scatter(h, 0.0), 0.0);
            assert_eq!(crush(0.3, 1.0, 0.0), 0.3);
            assert!((enhance(-3.0, -1.0, 0.0) - 1.0).abs() < 1e-12);
        }
    }

    #[test]
    fn each_warp_does_what_its_name_says() {
        // Shift: two kilohertz at the top, a quarter of it at half way.
        assert!((shift(1_000.0, 1.0) - 3_000.0).abs() < 1e-9);
        assert!((shift(1_000.0, -0.5) - 500.0).abs() < 1e-9);
        // Stretch keeps the fundamental and spreads the rest; the harmonic one stays on
        // harmonics.
        assert!((stretch(220.0, 220.0, 1.0) - 220.0).abs() < 1e-6);
        assert!(stretch(880.0, 220.0, 1.0) > 880.0 * 1.4);
        let moved = harmonic_stretch(880.0, 220.0, 1.0) / 220.0;
        assert!((moved - floor(moved)).abs() < 1e-9 && moved > 4.0);
        // Odd/Even: the evens gone at 100 %, the odd ones (above the fundamental) at −100 %.
        assert_eq!(odd_even(2.0, 1.0), 0.0);
        assert_eq!(odd_even(3.0, 1.0), 1.0);
        assert_eq!(odd_even(3.0, -1.0), 0.0);
        assert_eq!(odd_even(1.0, -1.0), 1.0);
        // Partials: the first one only at 100 %, the first 32 at half way.
        assert_eq!(partials(1.0, 1.0), 1.0);
        assert_eq!(partials(2.0, 1.0), 0.0);
        assert_eq!(partials(32.0, 0.5), 1.0);
        assert_eq!(partials(34.0, 0.5), 0.0);
        // Tilt: twelve decibels an octave.
        let db = 20.0 * tilt(2.0, 1.0).log10();
        assert!((db - 12.04).abs() < 0.05, "{db}");
        // Random: seeded, the same draw again, a level no higher than unity.
        assert_eq!(random(5.0, 1.0, 11), random(5.0, 1.0, 11));
        assert_ne!(random(5.0, 1.0, 11), random(6.0, 1.0, 11));
        assert!((0.0..=1.0).contains(&random(5.0, 1.0, 11)));
        // Crush drops what is far down and steps what is left.
        assert_eq!(crush(1e-6, 1.0, 1.0), 0.0);
        assert!(crush(0.5, 1.0, 0.5) > 0.0);
        // Enhance raises a peak over its envelope and pulls it in when negative.
        assert!(enhance(0.0, -2.0, 1.0) > 1.0);
        assert!(enhance(0.0, -2.0, -1.0) < 1.0);
        // The smear's time constant grows with the amount.
        assert!(smear_coefficient(1.0, 512, 48_000.0) > smear_coefficient(0.1, 512, 48_000.0));
        assert_eq!(blur_reach(1.0), 24);
    }

    #[test]
    fn the_band_limits_and_the_filter_shapes_hold_their_lines() {
        let at = |hz: f64| hz.log2();
        // The band: unity inside, silence a sixth of an octave out.
        let low = Some(at(200.0));
        let high = Some(at(2_000.0));
        assert_eq!(band(at(1_000.0), low, high), 1.0);
        assert_eq!(band(at(150.0), low, high), 0.0);
        assert_eq!(band(at(2_500.0), low, high), 0.0);
        assert_eq!(band(at(30.0), None, None), 1.0);
        // The filter around 1 kHz.
        let x = |hz: f64| (hz / 1_000.0).log2();
        let flat = [255.0_f32; MASK_POINTS];
        assert_eq!(filter(Filter::LowPass, x(500.0), 0.5, None, &flat), 1.0);
        assert!(filter(Filter::LowPass, x(8_000.0), 0.5, None, &flat) < 1e-9);
        assert_eq!(filter(Filter::HighPass, x(4_000.0), 0.5, None, &flat), 1.0);
        assert!(filter(Filter::HighPass, x(100.0), 0.5, None, &flat) < 1e-9);
        assert!((filter(Filter::BandPass, 0.0, 0.5, None, &flat) - 1.0).abs() < 1e-12);
        assert!(filter(Filter::BandReject, 0.0, 0.5, None, &flat) < 1e-12);
        assert!((filter(Filter::Peak, 0.0, 0.5, None, &flat) - 4.0).abs() < 1e-12);
        // The comb's teeth at the cutoff's multiples, its gaps between.
        assert!((filter(Filter::Comb, x(2_000.0), 0.5, None, &flat) - 1.0).abs() < 1e-6);
        assert!(filter(Filter::Comb, x(2_500.0), 0.5, None, &flat) < 1e-6);
        assert!(filter(Filter::CombInverted, x(2_500.0), 0.5, None, &flat) > 0.999);
        // No drawn mask passes everything; a drawn one is read along its ten octaves.
        assert_eq!(filter(Filter::DrawnMask, 2.0, 0.5, None, &flat), 1.0);
        let mut ramp = [0.0_f32; MASK_POINTS];
        for (point, value) in ramp.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let level = point as f32 / (MASK_POINTS - 1) as f32;
            *value = level;
        }
        assert!(mask_at(&ramp, -5.0).abs() < 1e-9);
        assert!((mask_at(&ramp, 0.0) - 0.5).abs() < 1e-6);
        assert!((mask_at(&ramp, 9.0) - 1.0).abs() < 1e-9);
        assert!((filter(Filter::TableMask, 0.0, 0.5, None, &ramp) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_envelope_follows_its_partials_and_fills_between() {
        let mut envelope = Envelope::default();
        envelope.clear();
        envelope.add(200.0, 1.0);
        envelope.add(3_200.0, 0.25);
        envelope.finish();
        assert!((envelope.log2_at(200.0) - 0.0).abs() < 0.3);
        assert!((envelope.log2_at(3_200.0) + 2.0).abs() < 0.3);
        // Between, a line in log; past the ends, held.
        let middle = envelope.log2_at(800.0);
        assert!(middle < 0.0 && middle > -2.0);
        assert!((envelope.log2_at(20_000.0) + 2.0).abs() < 0.3);
        envelope.clear();
        envelope.finish();
        assert_eq!(envelope.log2_at(1_000.0), SILENT);
    }

    #[test]
    fn a_fractional_move_gives_back_what_its_read_takes() {
        let gains = shift_gains();
        // A whole bin moves nothing and gives nothing back.
        assert_eq!(gains.cubic(0.0), 1.0);
        assert_eq!(gains.linear(0.0), 1.0);
        assert_eq!(gains.cubic(1.0), 1.0);
        // Half way, the straight line loses most (about 0.9 dB), the four-point read far less.
        let line = 20.0 * gains.linear(0.5).log10();
        let cubic = 20.0 * gains.cubic(0.5).log10();
        assert!(line > 0.6 && line < 1.2, "{line}");
        assert!(cubic > 0.0 && cubic < line / 2.0, "{cubic}");
        // The weights interpolate: they sum to one and pass through their points.
        for x in [0.0, 0.25, 0.5, 0.9] {
            let w = lagrange(x);
            assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
        assert_eq!(lagrange(0.0), [0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn the_lobe_is_the_windows_transform() {
        // ⛔ The lobe against a direct sum of the window at a few offsets, and its sidelobes cut
        // where they are under −92 dB.
        let size = 2_048;
        let kernel = Kernel::new(size);
        let direct = |x: f64| -> f64 {
            (0..size)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss, clippy::cast_possible_wrap)]
                    let m = n as f64 - (size / 2) as f64;
                    #[allow(clippy::cast_precision_loss)]
                    let angle = core::f64::consts::TAU * x * m / size as f64;
                    blackman_harris(n, size) * angle.cos()
                })
                .sum()
        };
        for x in [0.0, 0.25, 0.5, 1.0, 1.7, 2.5, 3.3, 3.99] {
            let want = direct(x);
            assert!(
                (kernel.at(x) - want).abs() < 1e-4 * direct(0.0),
                "{x}: {} against {want}",
                kernel.at(x)
            );
            assert!((kernel.at(-x) - kernel.at(x)).abs() < 1e-12);
        }
        let peak = kernel.at(0.0);
        assert!((peak / size as f64 - BLACKMAN_HARRIS[0]).abs() < 1e-3);
        assert!(kernel.at(4.5).abs() < peak * 10f64.powf(-90.0 / 20.0));
        assert_eq!(kernel.at(99.0), 0.0);
    }
}
