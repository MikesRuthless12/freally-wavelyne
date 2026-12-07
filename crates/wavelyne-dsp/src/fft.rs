//! ⛔ **One transform, one window, one set of ballistics** — every analyser in
//! all 75 panels reads from here.
//!
//! ▶ **§ 3.5: "a grid that is drawn but not calibrated is a lie with gridlines
//! on it."** Gate 9 of the suite feeds a −20 dBFS sine at 1 kHz into every
//! device that draws a spectrum and asserts the display reads −20 dB at 1 kHz.
//! That gate passes because of [`Analyser::calibration`] and
//! [`Window::lobe_half_width`] together: the power across the window's main
//! lobe is summed and the transform's length and window energy divided back
//! out, so a bin reads the amplitude of the sinusoid in it wherever between two
//! bin centres that sinusoid actually fell. ⚠ Dividing a peak bin by the
//! window's coherent gain — the obvious version — reads up to 0.8 dB low, and
//! reads it *consistently*, which is what makes it look correct.
//!
//! ⚠ **Blackman–Harris, 4096 points, 75 % overlap** is the default the standard
//! names. The window matters more than the size for a spectrum a producer reads:
//! a Hann window's −31 dB sidelobes smear a loud low fundamental across the
//! whole display, and the producer learns to distrust it.
//!
//! ⛔ **Nothing here runs on the audio thread.** The audio thread writes a
//! [`crate::ring::SampleRing`]; a worker calls [`Analyser::push_window`]. § 3.5,
//! and gate 10 asserts the worker stops entirely when the panel is not visible.

use crate::complex::Complex;

/// ⛔ **The transform sizes an analyser will run.**
///
/// ⚠ Powers of two only — the transform is radix-2 — and bounded at both ends:
/// 256 has no resolution below 200 Hz, and 16384 at 75 % overlap is more work
/// per second than a panel can draw.
pub const SIZES: [usize; 7] = [256, 512, 1_024, 2_048, 4_096, 8_192, 16_384];

/// The size § 3.5 names as the default.
pub const DEFAULT_SIZE: usize = 4_096;

/// ⛔ **An in-place radix-2 FFT**, decimation in time.
///
/// ⚠ **Written out rather than pulled in.** `rustfft` is excellent and it is a
/// dependency, a licence row, a supply-chain entry and a build-time cost for one
/// function this crate calls at 30 Hz on a worker. `docs/prd.md` § 2.2: a
/// dependency earns its place.
///
/// ⚠ A length that is not a power of two is left untouched rather than
/// panicking — a panel asking for a bad size draws a flat line, which is
/// visible, rather than taking the process down.
pub fn transform(data: &mut [Complex]) {
    let length = data.len();
    if length < 2 || !length.is_power_of_two() {
        return;
    }

    bit_reverse(data);

    // Butterflies.
    //
    // ⚠ **One twiddle per (stage, offset), not one per butterfly.** The twiddle
    // depends on the offset alone, so the offset is the outer loop and every
    // group of the stage reuses it — the same `from_angle` of the same angle,
    // so the same bits, `length / span` times fewer `sin`/`cos`. The butterflies
    // of one stage touch disjoint pairs, so their order does not matter.
    let mut span = 2;
    while span <= length {
        #[allow(clippy::cast_precision_loss)]
        let step = -core::f64::consts::TAU / span as f64;
        for offset in 0..span / 2 {
            #[allow(clippy::cast_precision_loss)]
            let twiddle = Complex::from_angle(step * offset as f64);
            for start in (0..length).step_by(span) {
                let low = data[start + offset];
                let high = data[start + offset + span / 2] * twiddle;
                data[start + offset] = low + high;
                data[start + offset + span / 2] = low - high;
            }
        }
        span <<= 1;
    }
}

/// The bit-reversal permutation a transform starts with. ⚠ `data` is a power of two long.
fn bit_reverse(data: &mut [Complex]) {
    let length = data.len();
    let mut target = 0_usize;
    for source in 1..length {
        let mut bit = length >> 1;
        while target & bit != 0 {
            target ^= bit;
            bit >>= 1;
        }
        target |= bit;
        if source < target {
            data.swap(source, target);
        }
    }
}

/// ⛔ **The same transform, planned** — for a caller that runs it many times a second, on the
/// audio thread: Wavelyne Wavetable's spectral oscillator (TASK-666) runs an inverse transform
/// per voice per hop, and analyses another oscillator per hop for its vocoder; Wavelyne
/// Multiband's linear-phase bands (`crate::crossover`, TASK-625) transform every hop at the frame
/// its producer chose, any power of two up to the plan's size.
///
/// ▶ **The one radix-2 decimation in time, its tables worked out once.** [`transform`] works
/// its twiddles out as it goes (a `sin` and a `cos` per stage and offset — 2,047 pairs at 2,048
/// points) and multiplies through [`Complex`]'s `mul_add`, a call into the C runtime on baseline
/// x86-64. Fine at 30 Hz on a panel's worker; a synth voice's hop is neither. This keeps the
/// same butterflies and the same sign, with the twiddles and the bit reversal tabled in
/// [`Plan::new`] and the products written as a multiply and an add.
/// `the_plan_and_the_transform_agree` holds the two to each other.
///
/// ⚠ [`transform`] is not rebuilt on this: the devices on it would move by a bit or two, and
/// their measured tests were written against those bits.
#[derive(Clone, Debug)]
pub struct Plan {
    /// Points, a power of two (at least two; 0 for the empty [`Plan::default`]).
    size: usize,
    /// `e^(−2πik/size)`, `k` in `0..size / 2`.
    twiddles: Vec<Complex>,
    /// Each position's bit-reversed partner.
    reversed: Vec<u32>,
}

impl Default for Plan {
    /// ⚠ **An empty plan**, for a holder that is built empty and planned later (the crossover's
    /// `BandFrames`): it transforms nothing (every slice is left untouched) and allocates nothing.
    fn default() -> Self {
        Self {
            size: 0,
            twiddles: Vec::new(),
            reversed: Vec::new(),
        }
    }
}

impl Plan {
    /// ⛔ **A plan for `size` points**, rounded up to a power of two of at least 2. Off the
    /// audio thread: it allocates.
    #[must_use]
    pub fn new(size: usize) -> Self {
        let size = size.max(2).next_power_of_two();
        let bits = size.trailing_zeros();
        #[allow(clippy::cast_precision_loss)]
        let twiddles = (0..size / 2)
            .map(|k| Complex::from_angle(-core::f64::consts::TAU * k as f64 / size as f64))
            .collect();
        #[allow(clippy::cast_possible_truncation)]
        let reversed = (0..size)
            .map(|index: usize| (index.reverse_bits() >> (usize::BITS - bits)) as u32)
            .collect();
        Self {
            size,
            twiddles,
            reversed,
        }
    }

    /// How many points it transforms.
    #[must_use]
    pub const fn size(&self) -> usize {
        self.size
    }

    /// Whether it transforms a slice `length` long: a power of two from 2 to its size.
    const fn takes(&self, length: usize) -> bool {
        length >= 2 && length.is_power_of_two() && length <= self.size
    }

    /// ⛔ **The forward transform, in place** — [`transform`]'s answer — of a slice of its size,
    /// or of any shorter power of two (its twiddles read with a stride: `e^(−2πik/n)` is entry
    /// `k·size/n`). A slice of any other length is left untouched. Allocates nothing.
    pub fn forward(&self, data: &mut [Complex]) {
        self.run(data, false);
    }

    /// ⛔ **The inverse transform, in place, scaled by `1 / n`** (`n` the slice's length), so
    /// `inverse(forward(x))` is `x` — of any length [`Self::forward`] takes; a slice of any
    /// other length is left untouched. Allocates nothing.
    pub fn inverse(&self, data: &mut [Complex]) {
        if !self.takes(data.len()) {
            return;
        }
        self.run(data, true);
        Self::scale(data);
    }

    /// ⛔⛔ **How many stages a transform of `length` points runs** in [`Self::stage`] — for a
    /// caller that spreads one transform over several blocks (TASK-636: Wavelyne EQ's longest
    /// linear-phase frames). The butterfly passes, `log2(length)` of them (the first with the bit
    /// reversal), and for the inverse one more, its `1 / n`. Zero for a length it does not take.
    #[must_use]
    pub const fn stages(&self, length: usize, inverse: bool) -> usize {
        if !self.takes(length) {
            return 0;
        }
        length.trailing_zeros() as usize + if inverse { 1 } else { 0 }
    }

    /// ⛔ **Stage `stage` of the forward or inverse transform of `data`** — run every stage from 0
    /// up to [`Self::stages`] in order and `data` is [`Self::forward`]'s or [`Self::inverse`]'s
    /// answer, to the bit (`a_staged_transform_is_the_transform_to_the_bit`): they are the same
    /// passes. Allocates nothing; a stage out of range, or a length it does not take, does nothing.
    pub fn stage(&self, data: &mut [Complex], inverse: bool, stage: usize) {
        let passes = self.stages(data.len(), false);
        if stage < passes {
            self.pass(data, inverse, stage);
        } else if inverse && stage == passes && passes > 0 {
            Self::scale(data);
        }
    }

    /// The inverse's `1 / n`.
    fn scale(data: &mut [Complex]) {
        #[allow(clippy::cast_precision_loss)]
        let scale = 1.0 / data.len() as f64;
        for value in data.iter_mut() {
            value.re *= scale;
            value.im *= scale;
        }
    }

    /// The butterflies, the twiddles conjugated for the inverse.
    fn run(&self, data: &mut [Complex], inverse: bool) {
        for stage in 0..self.stages(data.len(), false) {
            self.pass(data, inverse, stage);
        }
    }

    /// One pass of the butterflies: the bit reversal and the first stage at `0`, then the stage
    /// whose groups span `2^(stage + 1)` points. ⚠ `data`'s length is one [`Self::takes`].
    fn pass(&self, data: &mut [Complex], inverse: bool, stage: usize) {
        let size = data.len();
        if stage == 0 {
            if size == self.size {
                for (index, &partner) in self.reversed.iter().enumerate() {
                    let partner = partner as usize;
                    if index < partner {
                        data.swap(index, partner);
                    }
                }
            } else {
                bit_reverse(data);
            }
            // ⚠ The first stage's twiddle is one: a sum and a difference.
            for pair in data.chunks_exact_mut(2) {
                let (low, high) = (pair[0], pair[1]);
                pair[0] = Complex::new(low.re + high.re, low.im + high.im);
                pair[1] = Complex::new(low.re - high.re, low.im - high.im);
            }
            return;
        }
        let sign = if inverse { -1.0 } else { 1.0 };
        let span = 2_usize << stage;
        let half = span / 2;
        let stride = self.size / span;
        for group in data.chunks_exact_mut(span) {
            let (lows, highs) = group.split_at_mut(half);
            for ((low, high), twiddle) in lows
                .iter_mut()
                .zip(highs.iter_mut())
                .zip(self.twiddles.iter().step_by(stride))
            {
                let (wr, wi) = (twiddle.re, sign * twiddle.im);
                let (tr, ti) = (high.re * wr - high.im * wi, high.re * wi + high.im * wr);
                let (lr, li) = (low.re, low.im);
                *low = Complex::new(lr + tr, li + ti);
                *high = Complex::new(lr - tr, li - ti);
            }
        }
    }
}

/// The window an analyser applies before transforming.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Window {
    /// −92 dB sidelobes. ⚠ The default, and § 3.5 names it.
    #[default]
    BlackmanHarris,
    /// −31 dB sidelobes, narrower main lobe. For a device that needs resolution
    /// more than it needs dynamic range.
    Hann,
    /// No window. ⛔ For a synchronous measurement only — a gate feeding an
    /// exact bin frequency. Never for a display.
    Rectangular,
}

impl Window {
    /// The window value at `index` of `length`.
    #[must_use]
    pub fn value(self, index: usize, length: usize) -> f64 {
        if length <= 1 {
            return 1.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let t = index as f64 / (length - 1) as f64;
        let tau = core::f64::consts::TAU;
        match self {
            Self::BlackmanHarris => {
                0.358_75 - 0.488_29 * (tau * t).cos() + 0.141_28 * (2.0 * tau * t).cos()
                    - 0.011_68 * (3.0 * tau * t).cos()
            }
            Self::Hann => 0.5 - 0.5 * (tau * t).cos(),
            Self::Rectangular => 1.0,
        }
    }

    /// ⛔ **How many bins the main lobe spans either side of its centre.**
    ///
    /// ▶ **This is what makes gate 9 pass, and it is the part usually skipped.**
    /// A tone almost never sits on a bin centre — 1 kHz at 48 kHz in a
    /// 4096-point transform lands on bin 85.33 — so its energy is split between
    /// neighbours and the tallest bin reads up to 0.8 dB low. That is
    /// *scalloping loss*, it is a property of every windowed transform, and a
    /// display that ignores it is uncalibrated however carefully its grid is
    /// drawn. Summing the power across the main lobe recovers the whole tone
    /// wherever it fell.
    ///
    /// ⚠ It costs nothing real: the main lobe width *is* the resolution, so
    /// nothing that could be distinguished is being blurred together.
    #[must_use]
    pub const fn lobe_half_width(self) -> usize {
        match self {
            Self::BlackmanHarris => 4,
            Self::Hann => 2,
            Self::Rectangular => 1,
        }
    }
}

/// How fast a display moves.
///
/// ⛔ **Stated once and constant across every analyser in the product**, § 3.5,
/// so two devices never disagree about the same signal.
#[derive(Clone, Copy, Debug)]
pub struct Ballistics {
    /// How fast a bin rises, as a per-frame coefficient.
    pub attack: f64,
    /// How fast a bin falls.
    pub decay: f64,
    /// How fast the peak-hold trace falls. ⚠ Much slower: it is there to be
    /// read, not to move.
    pub peak_decay: f64,
}

impl Default for Ballistics {
    /// ⚠ At the 30 Hz a panel draws at: rise in about 30 ms, fall in about
    /// 500 ms, peak hold falling at roughly 20 dB per second.
    fn default() -> Self {
        Self {
            attack: 0.6,
            decay: 0.08,
            peak_decay: 0.02,
        }
    }
}

/// ⛔ **The bottom of the drawn frequency axis**, in hertz. ⚠ § 3.5.
pub const AXIS_LOW_HZ: f64 = 20.0;

/// And the top.
pub const AXIS_HIGH_HZ: f64 = 20_000.0;

/// ⛔ **How many points every curve and every spectrum in the product is drawn
/// at.**
///
/// ▶ **One number, because two pictures of one thing have to line up.** § 3.5:
/// *"the curve the device applies draws on the same axes as the spectrum, not
/// beside it. An EQ curve floating above its own analyser is two pictures of one
/// thing."* They can only share axes if they share a sampling, and 256 points
/// across 500-odd pixels is finer than a display can show.
pub const AXIS_POINTS: usize = 256;

/// ⛔ **The frequency point `index` of the drawn axis sits at.**
///
/// ▶ **Logarithmic, because hearing is.** A linear axis puts everything below
/// 2 kHz into the first tenth of a panel, which is where music is. ⚠ One
/// function, so a curve and a spectrum drawn on "the same axes" really are.
#[must_use]
pub fn axis_hz(index: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let travel = index as f64 / (AXIS_POINTS - 1).max(1) as f64;
    AXIS_LOW_HZ * (AXIS_HIGH_HZ / AXIS_LOW_HZ).powf(travel.clamp(0.0, 1.0))
}

/// ⛔ **The analyser every spectrum in the product is drawn from.**
#[derive(Clone, Debug)]
pub struct Analyser {
    /// Transform length.
    size: usize,
    /// Which window.
    window: Window,
    /// The window, evaluated once.
    window_table: Vec<f64>,
    /// Working buffer.
    scratch: Vec<Complex>,
    /// Σ w[n]², for the power calibration.
    window_power: f64,
    /// Per-bin power, before the main-lobe sum. Preallocated.
    power: Vec<f64>,
    /// The smoothed magnitude of each bin, in decibels.
    bins_db: Vec<f64>,
    /// The peak-hold trace, in decibels.
    peaks_db: Vec<f64>,
    /// How fast it moves.
    ballistics: Ballistics,
    /// The rate the samples arrived at.
    sample_rate: f64,
    /// Whether a window has ever been pushed.
    primed: bool,
}

impl Analyser {
    /// An analyser of `size` points at `sample_rate`.
    ///
    /// ⚠ A size that is not in [`SIZES`] is rounded to the nearest that is.
    #[must_use]
    pub fn new(size: usize, sample_rate: f64) -> Self {
        let size = SIZES
            .iter()
            .copied()
            .min_by_key(|candidate| candidate.abs_diff(size))
            .unwrap_or(DEFAULT_SIZE);
        let window = Window::default();
        let window_table: Vec<f64> = (0..size).map(|n| window.value(n, size)).collect();
        let window_power = window_table.iter().map(|w| w * w).sum();
        Self {
            size,
            window,
            window_table,
            window_power,
            power: vec![0.0; size / 2 + 1],
            scratch: vec![Complex::ZERO; size],
            bins_db: vec![crate::level::SILENCE_DB; size / 2 + 1],
            peaks_db: vec![crate::level::SILENCE_DB; size / 2 + 1],
            ballistics: Ballistics::default(),
            sample_rate,
            primed: false,
        }
    }

    /// The transform length.
    #[must_use]
    pub const fn size(&self) -> usize {
        self.size
    }

    /// Which window.
    #[must_use]
    pub const fn window(&self) -> Window {
        self.window
    }

    /// Change the window. ⚠ The table is rebuilt, which allocates nothing
    /// because the length has not changed.
    pub fn set_window(&mut self, window: Window) {
        self.window = window;
        for (index, slot) in self.window_table.iter_mut().enumerate() {
            *slot = window.value(index, self.size);
        }
        self.window_power = self.window_table.iter().map(|w| w * w).sum();
    }

    /// ⛔ **The factor that turns main-lobe power into amplitude.**
    ///
    /// A sinusoid of amplitude `A` through a window `w` puts `A²·N·Σw²/4` into
    /// the positive half of its main lobe, wherever inside that lobe it
    /// actually fell. So `A = √(4·P / (N·Σw²))`, and this is the `4/(N·Σw²)`.
    /// ⚠ It is a *power* calibration on purpose — see
    /// [`Window::lobe_half_width`] for why a peak-bin magnitude cannot be one.
    #[must_use]
    pub fn calibration(&self) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let length = self.size as f64;
        4.0 / (length * self.window_power)
    }

    /// The centre frequency of bin `index`.
    #[must_use]
    pub fn bin_frequency(&self, index: usize) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let numerator = index as f64 * self.sample_rate;
        #[allow(clippy::cast_precision_loss)]
        let denominator = self.size as f64;
        numerator / denominator
    }

    /// The smoothed spectrum, in dBFS.
    #[must_use]
    pub fn bins_db(&self) -> &[f64] {
        &self.bins_db
    }

    /// The peak-hold trace, in dBFS.
    #[must_use]
    pub fn peaks_db(&self) -> &[f64] {
        &self.peaks_db
    }

    /// ⛔ **The RAW per-bin power, before the main-lobe sum** — what a band
    /// reduction must add up.
    ///
    /// ⚠ **`bins_db` cannot be summed and this exists because of that.** Each
    /// entry of `bins_db` is the power of the whole main lobe around that bin,
    /// which is exactly right for reading one tone's level off a display and
    /// exactly wrong for adding a range together: neighbouring entries share the
    /// same power, so a sum counts it `2·lobe_half_width + 1` times over. ⛔ A
    /// third-octave reduction built on `bins_db` therefore reports WIDER bands as
    /// louder purely because they hold more bins — a 125 Hz tone reads loudest in
    /// the 160 Hz band, which is how this was found.
    ///
    /// ⚠ Multiply the sum by [`Self::calibration`] before converting: these are
    /// `|X[k]|²` and the calibration is what turns lobe power into amplitude
    /// squared. Unsmoothed and instantaneous — any averaging is the caller's, and
    /// stating it there beats two smoothers disagreeing about the same second.
    #[must_use]
    pub fn bins_power(&self) -> &[f64] {
        &self.power
    }

    /// Forget everything.
    pub fn reset(&mut self) {
        self.bins_db.fill(crate::level::SILENCE_DB);
        self.peaks_db.fill(crate::level::SILENCE_DB);
        self.primed = false;
    }

    /// ⛔ **One window of samples.** Worker thread.
    ///
    /// ⚠ A window shorter than [`Self::size`] is zero-padded, which is correct
    /// and which costs resolution — a panel that has only just opened draws a
    /// blurry frame rather than nothing.
    pub fn push_window(&mut self, samples: &[f32]) {
        for (index, slot) in self.scratch.iter_mut().enumerate() {
            let sample = samples.get(index).copied().unwrap_or(0.0);
            *slot = Complex::new(f64::from(sample) * self.window_table[index], 0.0);
        }
        transform(&mut self.scratch);

        // ⚠ DC and Nyquist carry half the power of an interior bin, because
        // they have no conjugate partner. Halving them is what lets one
        // calibration serve the whole display instead of the ends reading 3 dB
        // high — a failure that *looks* fine on any signal but a constant.
        for (index, slot) in self.power.iter_mut().enumerate() {
            let lonely = index == 0 || index * 2 == self.size;
            *slot = self.scratch[index].norm_sqr() * if lonely { 0.5 } else { 1.0 };
        }

        let calibration = self.calibration();
        let half_width = self.window.lobe_half_width();
        let Ballistics {
            attack,
            decay,
            peak_decay,
        } = self.ballistics;
        for index in 0..self.bins_db.len() {
            let low = index.saturating_sub(half_width);
            let high = (index + half_width).min(self.power.len() - 1);
            let lobe: f64 = self.power[low..=high].iter().sum();
            let db = crate::level::to_db((lobe * calibration).max(0.0).sqrt());

            let previous = self.bins_db[index];
            self.bins_db[index] = if !self.primed || db > previous {
                attack.mul_add(db - previous, previous)
            } else {
                decay.mul_add(db - previous, previous)
            };
            let peak = self.peaks_db[index];
            self.peaks_db[index] = if db > peak {
                db
            } else {
                peak_decay.mul_add(db - peak, peak)
            };
        }
        self.primed = true;
    }

    /// ⛔ **The reading at a frequency**, interpolated between bins.
    ///
    /// This is what a panel's cursor readout and gate 9 both ask.
    #[must_use]
    pub fn db_at(&self, freq_hz: f64) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let exact = freq_hz * self.size as f64 / self.sample_rate;
        if exact <= 0.0 {
            return self
                .bins_db
                .first()
                .copied()
                .unwrap_or(crate::level::SILENCE_DB);
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let low = exact.floor() as usize;
        let Some(lower) = self.bins_db.get(low) else {
            return self
                .bins_db
                .last()
                .copied()
                .unwrap_or(crate::level::SILENCE_DB);
        };
        let upper = self.bins_db.get(low + 1).copied().unwrap_or(*lower);
        let fraction = exact - exact.floor();
        // ⚠ Interpolate in **linear** magnitude, not in decibels: a logarithmic
        // interpolation between two bins reads low in the trough between them,
        // which is exactly where a producer looks for a notch.
        let low_linear = crate::level::from_db(*lower);
        let high_linear = crate::level::from_db(upper);
        crate::level::to_db(fraction.mul_add(high_linear - low_linear, low_linear))
    }
}

/// ⛔ **Octave-dependent smoothing**, § 3.5.
///
/// ▶ *"About 1/24-octave low, widening to 1/6 high. Without this the top of the
/// display is grass and the producer learns to ignore it, which is the worst
/// outcome an analyser can have."*
///
/// ⚠ It smooths in **decibels**, deliberately: the eye reads the display
/// logarithmically, and a linear-magnitude average lets one loud bin dominate a
/// whole band the way it does not look like it should.
pub fn smooth_octaves(
    bins_db: &[f64],
    out: &mut [f64],
    bin_frequency: impl Fn(usize) -> f64,
    low_fraction: f64,
    high_fraction: f64,
) {
    let count = bins_db.len().min(out.len());
    for index in 0..count {
        let centre = bin_frequency(index);
        if centre <= 0.0 {
            out[index] = bins_db[index];
            continue;
        }
        // The smoothing width widens with log frequency: `low_fraction` of an
        // octave at 20 Hz, `high_fraction` at 20 kHz.
        let position = ((centre / 20.0).log2() / 1_000.0_f64.log2()).clamp(0.0, 1.0);
        let fraction = position.mul_add(high_fraction - low_fraction, low_fraction);
        let ratio = 2.0_f64.powf(fraction * 0.5);
        let low_hz = centre / ratio;
        let high_hz = centre * ratio;

        let mut sum = 0.0;
        let mut used = 0.0;
        for (other, db) in bins_db.iter().enumerate().take(count) {
            let frequency = bin_frequency(other);
            if frequency >= low_hz && frequency <= high_hz {
                sum += db;
                used += 1.0;
            }
        }
        out[index] = if used > 0.0 {
            sum / used
        } else {
            bins_db[index]
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    #[test]
    fn the_transform_inverts_by_conjugation() {
        let mut data: Vec<Complex> = (0..64)
            .map(|n| Complex::new(f64::from(n).sin(), f64::from(n).cos()))
            .collect();
        let original = data.clone();
        transform(&mut data);
        // Inverse: conjugate, forward, conjugate, scale.
        for slot in &mut data {
            *slot = Complex::new(slot.re, -slot.im);
        }
        transform(&mut data);
        for (index, slot) in data.iter().enumerate() {
            let back = Complex::new(slot.re / 64.0, -slot.im / 64.0);
            assert!((back.re - original[index].re).abs() < 1e-9);
            assert!((back.im - original[index].im).abs() < 1e-9);
        }
    }

    #[test]
    fn a_staged_transform_is_the_transform_to_the_bit() {
        // ⛔ TASK-636: every stage of `Plan::stage` in order is `forward`/`inverse`, to the bit,
        // at the plan's size and below it.
        let plan = Plan::new(4_096);
        for length in [2_usize, 64, 1_024, 4_096] {
            let data: Vec<Complex> = (0..length)
                .map(|index| {
                    #[allow(clippy::cast_precision_loss)]
                    let x = index as f64;
                    Complex::new((x * 0.37).sin(), (x * 0.11).cos())
                })
                .collect();
            for inverse in [false, true] {
                let mut whole = data.clone();
                if inverse {
                    plan.inverse(&mut whole);
                } else {
                    plan.forward(&mut whole);
                }
                let mut staged = data.clone();
                for stage in 0..plan.stages(length, inverse) {
                    plan.stage(&mut staged, inverse, stage);
                }
                let bits = |values: &[Complex]| {
                    values
                        .iter()
                        .flat_map(|value| [value.re.to_bits(), value.im.to_bits()])
                        .collect::<Vec<_>>()
                };
                assert_eq!(
                    bits(&whole),
                    bits(&staged),
                    "{length} points, inverse {inverse}"
                );
            }
        }
        assert_eq!(plan.stages(4_096, false), 12);
        assert_eq!(plan.stages(4_096, true), 13);
        assert_eq!(plan.stages(8_192, false), 0);
    }

    #[test]
    fn the_plan_and_the_transform_agree() {
        // ⛔ The planned transform is the same transform: the same sign, the same bins, to a
        // rounding, at every size from 2 to 8,192 — and its inverse undoes it.
        for bits in 1..=13 {
            let size = 1_usize << bits;
            let input: Vec<Complex> = (0..size)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let x = n as f64;
                    Complex::new((x * 0.37).sin() + 0.25, (x * 1.31).cos() - 0.5)
                })
                .collect();
            let mut planned = input.clone();
            let mut reference = input.clone();
            let plan = Plan::new(size);
            assert_eq!(plan.size(), size);
            plan.forward(&mut planned);
            transform(&mut reference);
            for (a, b) in planned.iter().zip(&reference) {
                assert!((a.re - b.re).abs() < 1e-9 && (a.im - b.im).abs() < 1e-9);
            }
            plan.inverse(&mut planned);
            for (a, b) in planned.iter().zip(&input) {
                assert!((a.re - b.re).abs() < 1e-12 && (a.im - b.im).abs() < 1e-12);
            }
        }
        // A slice of the wrong length is left alone, and a size is made a power of two.
        let mut wrong = vec![Complex::ONE; 7];
        Plan::new(8).forward(&mut wrong);
        Plan::new(8).inverse(&mut wrong);
        assert!(wrong.iter().all(|value| *value == Complex::ONE));
        assert_eq!(Plan::new(3).size(), 4);
        assert_eq!(Plan::new(0).size(), 2);
    }

    #[test]
    fn a_plan_transforms_every_shorter_frame_with_its_one_table() {
        // ⛔ TASK-625: one plan at the largest frame transforms every power of two under it (its
        // table read with a stride), agreeing with the worked-out transform to rounding, and its
        // inverse undoes it; a frame longer than the plan is left alone.
        let plan = Plan::new(4_096);
        for length in [2, 8, 256, 1_024, 4_096] {
            let signal: Vec<Complex> = (0..length)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let x = n as f64;
                    Complex::new((x * 0.37).sin() + 0.2 * (x * 1.9).cos(), (x * 0.11).cos())
                })
                .collect();
            let (mut worked, mut planned) = (signal.clone(), signal.clone());
            transform(&mut worked);
            plan.forward(&mut planned);
            for (a, b) in worked.iter().zip(&planned) {
                assert!(
                    (a.re - b.re).abs() < 1e-9 && (a.im - b.im).abs() < 1e-9,
                    "{length}"
                );
            }
            plan.inverse(&mut planned);
            for (a, b) in planned.iter().zip(&signal) {
                assert!(
                    (a.re - b.re).abs() < 1e-12 && (a.im - b.im).abs() < 1e-12,
                    "{length}"
                );
            }
        }
        let long: Vec<Complex> = (0..64).map(|n| Complex::new(f64::from(n), 0.0)).collect();
        let mut untouched = long.clone();
        Plan::new(8).forward(&mut untouched);
        assert_eq!(untouched, long);
    }

    #[test]
    fn a_length_that_is_not_a_power_of_two_is_left_alone_rather_than_panicking() {
        let mut data = vec![Complex::new(1.0, 0.0); 100];
        transform(&mut data);
        assert!(data.iter().all(|value| (value.re - 1.0).abs() < 1e-12));
    }

    #[test]
    fn a_minus_twenty_dbfs_sine_at_one_kilohertz_reads_minus_twenty() {
        // ⛔⛔ GATE 9. "One test, run twenty-odd times, and it is the difference
        // between a real analyser and a moving picture."
        let mut analyser = Analyser::new(DEFAULT_SIZE, RATE);
        let amplitude = crate::level::from_db(-20.0);
        let window: Vec<f32> = (0..DEFAULT_SIZE)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
                (amplitude * phase.sin()) as f32
            })
            .collect();
        // Several windows so the ballistics settle.
        for _ in 0..40 {
            analyser.push_window(&window);
        }
        let reading = analyser.db_at(1_000.0);
        assert!(
            (reading - -20.0).abs() < 0.5,
            "the analyser read {reading:.3} dB for a −20 dBFS sine"
        );
    }

    #[test]
    fn the_calibration_holds_at_every_window_and_every_size() {
        for size in [1_024, 4_096, 8_192] {
            for window in [Window::BlackmanHarris, Window::Hann] {
                let mut analyser = Analyser::new(size, RATE);
                analyser.set_window(window);
                let amplitude = crate::level::from_db(-12.0);
                let samples: Vec<f32> = (0..size)
                    .map(|n| {
                        #[allow(clippy::cast_precision_loss)]
                        let phase = core::f64::consts::TAU * 2_000.0 * n as f64 / RATE;
                        (amplitude * phase.sin()) as f32
                    })
                    .collect();
                for _ in 0..40 {
                    analyser.push_window(&samples);
                }
                let reading = analyser.db_at(2_000.0);
                assert!(
                    (reading - -12.0).abs() < 0.6,
                    "{size} points, {window:?}: read {reading:.3}"
                );
            }
        }
    }

    #[test]
    fn full_scale_reads_zero_and_silence_reads_the_floor() {
        let mut analyser = Analyser::new(2_048, RATE);
        let full: Vec<f32> = (0..2_048)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
                phase.sin() as f32
            })
            .collect();
        for _ in 0..40 {
            analyser.push_window(&full);
        }
        assert!(analyser.db_at(1_000.0).abs() < 0.5);

        let mut quiet = Analyser::new(2_048, RATE);
        for _ in 0..40 {
            quiet.push_window(&vec![0.0; 2_048]);
        }
        assert!(quiet.db_at(1_000.0) < -150.0);
        assert!(quiet.db_at(1_000.0).is_finite());
    }

    #[test]
    fn the_peak_hold_falls_more_slowly_than_the_trace() {
        let mut analyser = Analyser::new(1_024, RATE);
        let loud: Vec<f32> = (0..1_024)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
                (0.5 * phase.sin()) as f32
            })
            .collect();
        for _ in 0..40 {
            analyser.push_window(&loud);
        }
        for _ in 0..10 {
            analyser.push_window(&vec![0.0; 1_024]);
        }
        let bin = (1_000.0 * 1_024.0 / RATE).round() as usize;
        assert!(
            analyser.peaks_db()[bin] > analyser.bins_db()[bin] + 10.0,
            "peak {} vs trace {}",
            analyser.peaks_db()[bin],
            analyser.bins_db()[bin]
        );
    }

    #[test]
    fn a_window_shorter_than_the_transform_is_padded_rather_than_refused() {
        let mut analyser = Analyser::new(1_024, RATE);
        analyser.push_window(&[0.1; 100]);
        assert!(analyser.bins_db().iter().all(|db| db.is_finite()));
    }

    #[test]
    fn smoothing_widens_with_frequency() {
        // ⛔ § 3.5's requirement, as a measurable property: a single loud bin
        // is spread over more neighbours high up than low down.
        let size = 4_096;
        let mut bins = vec![-120.0_f64; size / 2 + 1];
        let low_bin = 20;
        let high_bin = 1_500;
        bins[low_bin] = 0.0;
        bins[high_bin] = 0.0;
        let mut out = vec![0.0_f64; bins.len()];
        #[allow(clippy::cast_precision_loss)]
        let frequency = |index: usize| index as f64 * RATE / size as f64;
        smooth_octaves(&bins, &mut out, frequency, 1.0 / 24.0, 1.0 / 6.0);

        let spread = |centre: usize| {
            // ⚠ The threshold is a hair above the floor on purpose. Averaging
            // one 0 dB bin into N bins of −120 lifts each by 120/N, so a
            // −119.0 cutoff finds the NARROW spread and misses the wide one —
            // the test would read exactly backwards.
            let mut count = 0;
            for (index, value) in out.iter().enumerate() {
                if *value > -119.9 && index.abs_diff(centre) < 400 {
                    count += 1;
                }
            }
            count
        };
        assert!(
            spread(high_bin) > spread(low_bin),
            "low spread {} was not narrower than high spread {}",
            spread(low_bin),
            spread(high_bin)
        );
    }

    #[test]
    fn an_out_of_range_size_is_rounded_to_one_that_exists() {
        assert_eq!(Analyser::new(3, RATE).size(), 256);
        assert_eq!(Analyser::new(1_000_000, RATE).size(), 16_384);
        assert_eq!(Analyser::new(3_000, RATE).size(), 2_048);
    }
}
