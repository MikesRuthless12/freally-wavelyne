//! ⛔⛔ **The convolver — written once, shared** (TASK-671; TASK-843's convolution device and
//! the effects rack's linear-phase splitter read it too).
//!
//! ▶ **An impulse response played against the signal, with no latency.** A long impulse cannot
//! be convolved sample by sample (a two-second room is 96,000 multiplies a sample), and a plain
//! FFT convolution is late by its block. So the impulse is cut three ways (the published zero-latency partitioning's
//! non-uniform partitioning, 1995, the lapsed Lake DSP family — clear in the patents check):
//!
//! | taps | how | why |
//! |---|---|---|
//! | `0 .. HEAD` | a direct FIR, every sample | the part that must answer at once |
//! | `HEAD .. LARGE` | overlap-save in blocks of [`HEAD`] (FFT of `2·HEAD`) | due no sooner than a block after it arrives |
//! | `LARGE ..` | overlap-save in blocks of [`LARGE`] (FFT of `2·LARGE`) | due no sooner than a large block after |
//!
//! A tier whose partitions start `P` taps in and are `P` long has a whole block in hand: its
//! input block is complete exactly when its first output is due. So the sum is the full
//! convolution **at zero latency**, and `a_long_impulse_is_the_direct_convolution_at_zero_latency`
//! holds it to direct convolution within a part in ten billion.
//!
//! ⚠ **The large tier's work is spread across its block**: the products against older input
//! spectra run a sixteenth at a time, each [`HEAD`] samples, so the block that completes a large
//! partition pays two transforms and one partition, not the whole tail.
//!
//! ⚠ **Both channels share every transform**: the left in the real part and the right in the
//! imaginary, split by the transform's symmetry. A stereo impulse (decorrelated sides) costs one
//! forward and one inverse transform a block, as a mono one does.
//!
//! ⛔ **Each tier's transform is planned** ([`fft::Plan`], its tables made with the convolver —
//! the integration follow-ups, 2026-11-14): no `sin` or `cos` on the audio thread, where every
//! block used to work its twiddles out twice.
//!
//! ## The impulse
//!
//! [`Impulse`] is the data: a producer's own file ([`Impulse::from_sample`]: untrusted, bounded,
//! refused when silent) or one made in code ([`generated`]: ⛔ never an impulse taken from
//! anywhere — rule 5), and the shaping a convolver offers, each off the audio thread: stretch,
//! a fade in, a shortened tail, high damping that darkens the tail as it goes, minimum phase,
//! and normalising to a fixed energy so every impulse sits at the same level.

use crate::complex::Complex;
use crate::fft;
use crate::sample::SampleData;

/// ⛔ The direct head's length, and the small tier's block.
pub const HEAD: usize = 128;

/// ⛔ The large tier's block (and where it starts).
pub const LARGE: usize = 2_048;

/// The longest an impulse may be, in seconds.
pub const MAX_SECONDS: f64 = 8.0;

/// ⛔ The longest an impulse may be, in taps, at any rate: eight seconds at 96 kHz.
pub const MAX_TAPS: usize = 786_432;

/// The most taps the minimum-phase conversion transforms (its transform is twice this).
pub const MINIMUM_PHASE_TAPS: usize = 1 << 17;

/// The most taps an impulse may have at `rate`.
#[must_use]
pub fn max_taps(rate: f64) -> usize {
    let rate = if rate.is_finite() && rate > 0.0 {
        rate
    } else {
        48_000.0
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let taps = (MAX_SECONDS * rate) as usize;
    taps.clamp(1, MAX_TAPS)
}

/// ⛔⛔ **A stereo impulse response.** Off the audio thread, all of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Impulse {
    /// The left side's taps.
    left: Vec<f64>,
    /// The right side's.
    right: Vec<f64>,
}

impl Impulse {
    /// ⛔ An impulse from two sides, bounded to [`MAX_TAPS`], every non-finite tap silence, the
    /// shorter side padded. `None` when it holds nothing.
    #[must_use]
    pub fn new(left: Vec<f64>, right: Vec<f64>) -> Option<Self> {
        let length = left.len().max(right.len()).min(MAX_TAPS);
        if length == 0 {
            return None;
        }
        let side = |mut taps: Vec<f64>| {
            taps.truncate(length);
            taps.resize(length, 0.0);
            for tap in &mut taps {
                if !tap.is_finite() {
                    *tap = 0.0;
                }
            }
            taps
        };
        let impulse = Self {
            left: side(left),
            right: side(right),
        };
        let mut last = impulse.left.len();
        while last > 0 && impulse.left[last - 1] == 0.0 && impulse.right[last - 1] == 0.0 {
            last -= 1;
        }
        if last == 0 {
            return None;
        }
        let mut impulse = impulse;
        impulse.left.truncate(last);
        impulse.right.truncate(last);
        Some(impulse)
    }

    /// The same taps on both sides.
    #[must_use]
    pub fn mono(taps: Vec<f64>) -> Option<Self> {
        Self::new(taps.clone(), taps)
    }

    /// ⛔ **A producer's own impulse file** at `rate` — ⚠ untrusted: resampled once to the
    /// session's rate through the sampler's band-limited head, cut to [`max_taps`], and `None`
    /// when it holds nothing but silence.
    #[must_use]
    pub fn from_sample(sample: &std::sync::Arc<SampleData>, rate: f64) -> Option<Self> {
        if sample.is_empty() {
            return None;
        }
        let at_rate = crate::sample::at_rate(sample, rate);
        let limit = max_taps(rate);
        let side = |channel: usize| -> Vec<f64> {
            at_rate
                .lane(channel)
                .iter()
                .take(limit)
                .map(|tap| f64::from(*tap))
                .collect()
        };
        Self::new(side(0), side(1))
    }

    /// How many taps.
    #[must_use]
    pub fn len(&self) -> usize {
        self.left.len()
    }

    /// Whether it has none (never, once built).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.left.is_empty()
    }

    /// The left side.
    #[must_use]
    pub fn left(&self) -> &[f64] {
        &self.left
    }

    /// The right side.
    #[must_use]
    pub fn right(&self) -> &[f64] {
        &self.right
    }

    /// ⛔ **Stretched in time by `factor`** (0.25 ..= 4), read through the sampler's
    /// band-limited head, so a shrunk impulse does not fold its top back down. Bounded to `limit`
    /// taps.
    #[must_use]
    pub fn stretched(&self, factor: f64, limit: usize) -> Self {
        let factor = if factor.is_finite() {
            factor.clamp(0.25, 4.0)
        } else {
            1.0
        };
        if (factor - 1.0).abs() < 1e-9 {
            return self.clone();
        }
        #[allow(clippy::cast_possible_truncation)]
        let narrow = |taps: &[f64]| -> Vec<f32> { taps.iter().map(|tap| *tap as f32).collect() };
        let (left, right) = (narrow(&self.left), narrow(&self.right));
        let ratio = 1.0 / factor;
        #[allow(clippy::cast_precision_loss)]
        let source = self.len() as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = ((source * factor).ceil() as usize).clamp(1, limit.max(1));
        let mut out = (Vec::with_capacity(length), Vec::with_capacity(length));
        for frame in 0..length {
            #[allow(clippy::cast_precision_loss)]
            let position = frame as f64 * ratio;
            let (l, r) = crate::sample::read_scaled_pair(&left, &right, position, ratio);
            out.0.push(l);
            out.1.push(r);
        }
        Self::new(out.0, out.1).unwrap_or_else(|| self.clone())
    }

    /// ⛔ **A fade in** over the first `samples`, a raised cosine.
    pub fn fade_in(&mut self, samples: usize) {
        let span = samples.min(self.len());
        if span == 0 {
            return;
        }
        for at in 0..span {
            #[allow(clippy::cast_precision_loss)]
            let travel = at as f64 / span as f64;
            let gain = 0.5 - 0.5 * (core::f64::consts::PI * travel).cos();
            self.left[at] *= gain;
            self.right[at] *= gain;
        }
    }

    /// ⛔ **The tail shortened** to `fraction` (0.01 ..= 1) of its length, the last quarter of
    /// what is kept faded out on a raised cosine. ⚠ At 1 nothing changes.
    pub fn shorten(&mut self, fraction: f64) {
        let fraction = if fraction.is_finite() {
            fraction.clamp(0.01, 1.0)
        } else {
            1.0
        };
        if fraction >= 1.0 {
            return;
        }
        #[allow(clippy::cast_precision_loss)]
        let length = self.len() as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let keep = ((length * fraction).round() as usize).clamp(1, self.len());
        self.left.truncate(keep);
        self.right.truncate(keep);
        let span = (keep / 4).max(1);
        for back in 0..span {
            #[allow(clippy::cast_precision_loss)]
            let travel = (back + 1) as f64 / (span + 1) as f64;
            let gain = 0.5 - 0.5 * (core::f64::consts::PI * travel).cos();
            let at = keep - 1 - back;
            self.left[at] *= gain;
            self.right[at] *= gain;
        }
    }

    /// ⛔ **High damping**: the tail darkened as it goes — a one-pole low-pass whose corner
    /// falls from 20 kHz at the first tap to `20 kHz · 0.02^amount` (400 Hz at full) at the last,
    /// exponentially, so the late reflections lose their top as a room's do. ⚠ At 0 nothing
    /// changes.
    pub fn damp(&mut self, amount: f64, rate: f64) {
        let amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if amount <= 0.0 || self.is_empty() {
            return;
        }
        let rate = if rate.is_finite() && rate > 0.0 {
            rate
        } else {
            48_000.0
        };
        #[allow(clippy::cast_precision_loss)]
        let length = self.len().max(2) as f64 - 1.0;
        let top = 20_000.0_f64.min(0.45 * rate);
        let mut state = [0.0_f64; 2];
        for at in 0..self.len() {
            #[allow(clippy::cast_precision_loss)]
            let travel = at as f64 / length;
            let corner = top * 0.02_f64.powf(amount * travel);
            let pole = (-core::f64::consts::TAU * corner / rate).exp();
            for (side, taps) in [&mut self.left, &mut self.right].into_iter().enumerate() {
                state[side] = taps[at] * (1.0 - pole) + state[side] * pole;
                taps[at] = state[side];
            }
        }
    }

    /// ⛔ **Minimum phase**: the same magnitude response with its energy as early as it can be
    /// — a speaker's or an EQ's impulse that rings before its peak loses the ring, and a room
    /// starts at once. By the real cepstrum (folded, exponentiated back) of the first
    /// [`MINIMUM_PHASE_TAPS`] taps; ⚠ a longer impulse keeps that many.
    ///
    /// ⚠ A static impulse of the producer's choosing is converted once, here, off the audio
    /// thread. ⛔ It is never a response built from the processed signal's own spectrum (the
    /// patents check's D3 is about that, in the STFT gain path; nothing here reads the signal).
    pub fn minimum_phase(&mut self) {
        let taps = self.len().min(MINIMUM_PHASE_TAPS);
        if taps < 2 {
            return;
        }
        // ⚠ Padded well past the impulse, so the folded cepstrum does not wrap onto itself (a
        // deep stop band's log decays slowly); a long impulse gets twice its length.
        let size = (16 * taps)
            .next_power_of_two()
            .min((2 * MINIMUM_PHASE_TAPS).max((2 * taps).next_power_of_two()));
        let plan = fft::Plan::new(size);
        let left = minimum_phase_side(&self.left[..taps], &plan);
        let right = minimum_phase_side(&self.right[..taps], &plan);
        if let Some(converted) = Self::new(left, right) {
            *self = converted;
        }
    }

    /// ⛔ **Normalised to a programme at `rate`**: the two sides' mean [`programme_power`] is
    /// one, so music through it comes out at about the level it went in, whatever the room or
    /// object. ⚠ Not white noise's energy (2026-11-15, presets-m13-c's finding): a resonant
    /// object such as the Speaker Box puts its energy where music is loudest, and played music
    /// 17 dB hot while the rooms played it within 3. ⚠ An impulse with no energy is left as it
    /// is.
    pub fn normalise(&mut self, rate: f64) {
        let rate = if rate.is_finite() && rate > 0.0 {
            rate
        } else {
            48_000.0
        };
        let plan = fft::Plan::new(self.len().max(PROGRAMME_POINTS));
        let power = (programme_power(&self.left, rate, &plan)
            + programme_power(&self.right, rate, &plan))
            / 2.0;
        if power > 0.0 && power.is_finite() {
            let gain = 1.0 / power.sqrt();
            for tap in self.left.iter_mut().chain(self.right.iter_mut()) {
                *tap *= gain;
            }
        }
    }
}

/// The band a programme's level is weighed over, in hertz.
const PROGRAMME_HZ: (f64, f64) = (20.0, 20_000.0);

/// The fewest points [`programme_power`] transforms, so a short impulse's spectrum is still
/// read finely at the bottom of the band (2.9 Hz apart at 48 kHz).
const PROGRAMME_POINTS: usize = 1 << 14;

/// ⛔ **`taps`' power gain on a programme**: its squared magnitude averaged over
/// [`PROGRAMME_HZ`] with pink weight (each octave counts the same, as music's long-term
/// spectrum falls), through `plan`'s transform (at least `taps`' length). Off the audio thread.
fn programme_power(taps: &[f64], rate: f64, plan: &fft::Plan) -> f64 {
    let size = plan.size();
    let mut spectrum = vec![Complex::ZERO; size];
    for (slot, tap) in spectrum.iter_mut().zip(taps) {
        slot.re = *tap;
    }
    plan.forward(&mut spectrum);
    let (low, high) = (PROGRAMME_HZ.0, PROGRAMME_HZ.1.min(0.45 * rate));
    #[allow(clippy::cast_precision_loss)]
    let spacing = rate / size as f64;
    let (mut weighed, mut weights) = (0.0, 0.0);
    for (bin, value) in spectrum.iter().enumerate().take(size / 2 + 1).skip(1) {
        #[allow(clippy::cast_precision_loss)]
        let hz = bin as f64 * spacing;
        if (low..=high).contains(&hz) {
            let weight = 1.0 / hz;
            weighed += weight * value.norm_sqr();
            weights += weight;
        }
    }
    if weights > 0.0 {
        weighed / weights
    } else {
        0.0
    }
}

/// One side, minimum phase, through `plan`'s transform.
fn minimum_phase_side(taps: &[f64], plan: &fft::Plan) -> Vec<f64> {
    let size = plan.size();
    let mut spectrum = vec![Complex::ZERO; size];
    for (slot, tap) in spectrum.iter_mut().zip(taps) {
        slot.re = *tap;
    }
    plan.forward(&mut spectrum);
    let peak = spectrum.iter().map(|bin| bin.abs()).fold(0.0_f64, f64::max);
    if peak <= 0.0 {
        return taps.to_vec();
    }
    // ⚠ A floor 200 dB under the peak, so a zero in the response is a deep notch, not a log of
    // zero.
    let floor = peak * 1e-10;
    for bin in &mut spectrum {
        *bin = Complex::new(bin.abs().max(floor).ln(), 0.0);
    }
    plan.inverse(&mut spectrum);
    // Fold the cepstrum: causal part doubled, anti-causal part dropped.
    let half = size / 2;
    for (at, value) in spectrum.iter_mut().enumerate() {
        if at == 0 || at == half {
            continue;
        }
        if at < half {
            value.re *= 2.0;
        } else {
            value.re = 0.0;
        }
        value.im = 0.0;
    }
    plan.forward(&mut spectrum);
    for bin in &mut spectrum {
        let magnitude = bin.re.exp();
        *bin = Complex::new(magnitude * bin.im.cos(), magnitude * bin.im.sin());
    }
    plan.inverse(&mut spectrum);
    spectrum.iter().take(taps.len()).map(|bin| bin.re).collect()
}

/// A complex number as a pair, multiplied and added without `mul_add` (a call into the C
/// runtime on the baseline target, per sample).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Bin {
    /// Real part.
    re: f64,
    /// Imaginary part.
    im: f64,
}

/// ⛔ One partitioned tier: blocks of `size`, partitions of `size` taps starting `size` in.
#[derive(Clone, Debug)]
struct Tier {
    /// The block and partition length.
    size: usize,
    /// How many partitions.
    partitions: usize,
    /// Each side's partition spectra, `partitions × (size + 1)` bins.
    filter: [Vec<Bin>; 2],
    /// Each side's input spectra, a ring of `partitions`, the same layout.
    spectra: [Vec<Bin>; 2],
    /// The ring slot of the newest input spectrum.
    newest: usize,
    /// Each side's last two blocks of input: `[previous | current]`.
    window: [Vec<f64>; 2],
    /// How far into the current block.
    fill: usize,
    /// The transform's working buffer.
    work: Vec<Complex>,
    /// ⛔ Its transform, planned (`2·size` points).
    plan: fft::Plan,
    /// Each side's sum of products, `size + 1` bins.
    sums: [Vec<Bin>; 2],
    /// Each side's output for the current block.
    out: [Vec<f64>; 2],
    /// Samples between two slices of the older partitions' products.
    step: usize,
    /// How many partitions each slice takes.
    per_slice: usize,
}

impl Tier {
    /// The tier of block `size` for taps `start .. start + partitions·size` of `impulse`.
    fn new(impulse: &Impulse, size: usize, partitions: usize, slices: usize) -> Self {
        let bins = size + 1;
        let mut tier = Self {
            size,
            partitions,
            filter: [
                vec![Bin::default(); partitions * bins],
                vec![Bin::default(); partitions * bins],
            ],
            spectra: [
                vec![Bin::default(); partitions * bins],
                vec![Bin::default(); partitions * bins],
            ],
            newest: 0,
            window: [vec![0.0; 2 * size], vec![0.0; 2 * size]],
            fill: 0,
            work: vec![Complex::ZERO; 2 * size],
            plan: fft::Plan::new(2 * size),
            sums: [vec![Bin::default(); bins], vec![Bin::default(); bins]],
            out: [vec![0.0; size], vec![0.0; size]],
            step: (size / slices.max(1)).max(1),
            per_slice: partitions.saturating_sub(1).div_ceil(slices.max(1)),
        };
        for partition in 0..partitions {
            let from = size + partition * size;
            tier.work.fill(Complex::ZERO);
            for at in 0..size {
                let tap = from + at;
                tier.work[at] = Complex::new(
                    impulse.left.get(tap).copied().unwrap_or(0.0),
                    impulse.right.get(tap).copied().unwrap_or(0.0),
                );
            }
            tier.plan.forward(&mut tier.work);
            for bin in 0..bins {
                let (left, right) = split(&tier.work, bin);
                tier.filter[0][partition * bins + bin] = left;
                tier.filter[1][partition * bins + bin] = right;
            }
        }
        tier
    }

    /// Empty it.
    fn reset(&mut self) {
        for side in 0..2 {
            self.spectra[side].fill(Bin::default());
            self.window[side].fill(0.0);
            self.sums[side].fill(Bin::default());
            self.out[side].fill(0.0);
        }
        self.fill = 0;
        self.newest = 0;
    }

    /// ⛔ One sample in, this tier's share of the output out.
    #[inline]
    fn tick(&mut self, left: f64, right: f64) -> (f64, f64) {
        if self.fill.is_multiple_of(self.step) {
            self.slice(self.fill / self.step);
        }
        let size = self.size;
        self.window[0][size + self.fill] = left;
        self.window[1][size + self.fill] = right;
        let out = (self.out[0][self.fill], self.out[1][self.fill]);
        self.fill += 1;
        if self.fill == size {
            self.fill = 0;
            self.boundary();
        }
        out
    }

    /// One slice of the older partitions' products, against the input spectra already held.
    fn slice(&mut self, index: usize) {
        let first = 1 + index * self.per_slice;
        let last = (first + self.per_slice).min(self.partitions);
        let bins = self.size + 1;
        for partition in first..last {
            let slot = (self.newest + self.partitions - (partition - 1)) % self.partitions;
            for side in 0..2 {
                let spectrum = &self.spectra[side][slot * bins..(slot + 1) * bins];
                let filter = &self.filter[side][partition * bins..(partition + 1) * bins];
                for ((sum, x), h) in self.sums[side].iter_mut().zip(spectrum).zip(filter) {
                    sum.re += x.re * h.re - x.im * h.im;
                    sum.im += x.re * h.im + x.im * h.re;
                }
            }
        }
    }

    /// ⛔ A block complete: its spectrum, the first partition's product, and the next block's
    /// output.
    fn boundary(&mut self) {
        let size = self.size;
        let n = 2 * size;
        let bins = size + 1;
        for at in 0..n {
            self.work[at] = Complex::new(self.window[0][at], self.window[1][at]);
        }
        self.plan.forward(&mut self.work);
        self.newest = (self.newest + 1) % self.partitions;
        let base = self.newest * bins;
        for bin in 0..bins {
            let (left, right) = split(&self.work, bin);
            self.spectra[0][base + bin] = left;
            self.spectra[1][base + bin] = right;
            for (side, x) in [left, right].into_iter().enumerate() {
                let h = self.filter[side][bin];
                let sum = &mut self.sums[side][bin];
                sum.re += x.re * h.re - x.im * h.im;
                sum.im += x.re * h.im + x.im * h.re;
            }
        }
        // ⚠ Both sides back into one spectrum, `left + j·right`, its upper half from the
        // symmetry of each — then one inverse transform: the left its real part, the right its
        // imaginary.
        for bin in 0..n {
            let (left, right) = if bin <= size {
                (self.sums[0][bin], self.sums[1][bin])
            } else {
                let mirror = n - bin;
                let (l, r) = (self.sums[0][mirror], self.sums[1][mirror]);
                (
                    Bin {
                        re: l.re,
                        im: -l.im,
                    },
                    Bin {
                        re: r.re,
                        im: -r.im,
                    },
                )
            };
            // left + j·right
            self.work[bin] = Complex::new(left.re - right.im, left.im + right.re);
        }
        self.plan.inverse(&mut self.work);
        for at in 0..size {
            let value = self.work[size + at];
            self.out[0][at] = value.re;
            self.out[1][at] = value.im;
        }
        for side in 0..2 {
            self.sums[side].fill(Bin::default());
            self.window[side].copy_within(size..n, 0);
        }
    }
}

/// Bin `bin` of a packed transform split into its two real sides' bins.
fn split(work: &[Complex], bin: usize) -> (Bin, Bin) {
    let n = work.len();
    let z = work[bin];
    let w = work[(n - bin) % n];
    // left = (z + conj(w)) / 2; right = (z − conj(w)) / 2j
    let left = Bin {
        re: 0.5 * (z.re + w.re),
        im: 0.5 * (z.im - w.im),
    };
    let right = Bin {
        re: 0.5 * (z.im + w.im),
        im: -0.5 * (z.re - w.re),
    };
    (left, right)
}

/// ⛔⛔ **A stereo convolver at zero latency.** Built off the audio thread from an
/// [`Impulse`]; [`Self::process`] allocates nothing.
#[derive(Clone, Debug, Default)]
pub struct Convolver {
    /// Each side's head taps, reversed.
    head: [Vec<f64>; 2],
    /// ⛔ Each side's last `head` inputs and then the piece being run — `head + HEAD` long —
    /// so every output's window is one slice of it.
    line: [Vec<f64>; 2],
    /// Each side's head sums for the piece, [`HEAD`] long.
    sums: [Vec<f64>; 2],
    /// The partitioned tiers, small then large.
    tiers: Vec<Tier>,
    /// How many taps it plays.
    taps: usize,
}

impl Convolver {
    /// ⛔ **A convolver for `impulse`.** Off the audio thread: it transforms every partition.
    #[must_use]
    pub fn new(impulse: &Impulse) -> Self {
        let taps = impulse.len();
        let head = taps.min(HEAD);
        let reversed = |side: &[f64]| -> Vec<f64> { side[..head].iter().rev().copied().collect() };
        let mut tiers = Vec::new();
        if taps > HEAD {
            let small = (taps - HEAD).div_ceil(HEAD).min((LARGE - HEAD) / HEAD);
            tiers.push(Tier::new(impulse, HEAD, small, 1));
        }
        if taps > LARGE {
            let large = (taps - LARGE).div_ceil(LARGE);
            tiers.push(Tier::new(impulse, LARGE, large, LARGE / HEAD));
        }
        Self {
            head: [reversed(&impulse.left), reversed(&impulse.right)],
            line: [vec![0.0; head + HEAD], vec![0.0; head + HEAD]],
            sums: [vec![0.0; HEAD], vec![0.0; HEAD]],
            tiers,
            taps,
        }
    }

    /// How many taps it plays; zero for a convolver with no impulse.
    #[must_use]
    pub const fn taps(&self) -> usize {
        self.taps
    }

    /// ⛔ Always zero: see the module's table.
    #[must_use]
    pub const fn latency(&self) -> u32 {
        0
    }

    /// Empty every buffer.
    pub fn reset(&mut self) {
        for side in &mut self.line {
            side.fill(0.0);
        }
        for tier in &mut self.tiers {
            tier.reset();
        }
    }

    /// ⛔⛔ **One block, in place: each side replaced by its convolution.** The audio thread:
    /// nothing allocated. ⚠ A convolver with no impulse answers silence.
    ///
    /// ⛔⛔ **The head, tap by tap over a piece** (TASK-655). Each output's head was a
    /// 128-term sum, each term waiting on the one before it — two such chains a sample, the
    /// adder's latency every term. ⚠ Now every output of a piece of up to [`HEAD`] is summed
    /// together, one tap at a time across all of them: each output still starts at zero and
    /// takes the same products in the same order, so every bit is what it was
    /// (`a_long_impulse_is_the_direct_convolution_at_zero_latency` and
    /// `the_head_by_the_piece_is_the_head_by_the_sample_to_the_bit`), and the tiers add theirs
    /// after it, frame by frame, as before.
    pub fn process(&mut self, left: &mut [f64], right: &mut [f64]) {
        let head = self.head[0].len();
        if head == 0 {
            left.fill(0.0);
            right.fill(0.0);
            return;
        }
        let frames = left.len().min(right.len());
        let mut at = 0;
        while at < frames {
            let take = (frames - at).min(HEAD);
            for (side, lane) in [&*left, &*right].into_iter().enumerate() {
                for (slot, x) in self.line[side][head..head + take]
                    .iter_mut()
                    .zip(&lane[at..at + take])
                {
                    *slot = finite(*x);
                }
                let sums = &mut self.sums[side][..take];
                sums.fill(0.0);
                for (offset, tap) in self.head[side].iter().enumerate() {
                    let window = &self.line[side][offset + 1..offset + 1 + take];
                    for (sum, x) in sums.iter_mut().zip(window) {
                        *sum += tap * x;
                    }
                }
            }
            for index in 0..take {
                let input = (self.line[0][head + index], self.line[1][head + index]);
                let mut out = (self.sums[0][index], self.sums[1][index]);
                for tier in &mut self.tiers {
                    let (a, b) = tier.tick(input.0, input.1);
                    out.0 += a;
                    out.1 += b;
                }
                left[at + index] = out.0;
                right[at + index] = out.1;
            }
            for side in &mut self.line {
                side.copy_within(take..take + head, 0);
            }
            at += take;
        }
    }
}

/// A sample, or silence if it is not a number.
fn finite(sample: f64) -> f64 {
    if sample.is_finite() {
        sample
    } else {
        0.0
    }
}

/// ⛔⛔ **The impulses made in code** — the convolver's own rooms and objects, every one drawn
/// from seeded noise and damped modes here (⛔ never an impulse response taken from anywhere,
/// rule 5). In the selector's order; ⚠ append, never insert: a project stores the index.
pub const GENERATED: &[&str] = &[
    "Small Room",
    "Large Room",
    "Concert Hall",
    "Cavern",
    "Bright Plate",
    "Coiled Spring",
    "Swell",
    "Gated Burst",
    "Speaker Box",
    "Metal Pipe",
    "Echo Taps",
];

/// How each noise-built impulse decays and fills.
#[derive(Clone, Copy, Debug)]
struct Space {
    /// The mid band's decay to −60 dB, in seconds.
    seconds: f64,
    /// The low band's decay against the mid's.
    low: f64,
    /// The high band's.
    high: f64,
    /// How many early reflections.
    early: usize,
    /// Where they end, in milliseconds.
    early_ms: f64,
    /// How long the tail takes to fill, in milliseconds.
    build_ms: f64,
}

/// ⛔ **Generated impulse `index` of [`GENERATED`] at `rate`**, both sides, normalised; the
/// same taps on every machine and every run. An index past the end is the first.
#[must_use]
pub fn generated(index: usize, rate: f64) -> Impulse {
    let rate = if rate.is_finite() && rate > 0.0 {
        rate
    } else {
        48_000.0
    };
    let index = if index < GENERATED.len() { index } else { 0 };
    let space = |seconds, low, high, early, early_ms, build_ms| Space {
        seconds,
        low,
        high,
        early,
        early_ms,
        build_ms,
    };
    let mut impulse = match index {
        0 => noise_space(rate, index, space(0.45, 1.1, 0.6, 12, 25.0, 6.0)),
        1 => noise_space(rate, index, space(1.0, 1.2, 0.55, 16, 60.0, 14.0)),
        2 => noise_space(rate, index, space(2.4, 1.3, 0.45, 20, 90.0, 30.0)),
        3 => noise_space(rate, index, space(5.5, 1.4, 0.4, 8, 200.0, 60.0)),
        4 => noise_space(rate, index, space(1.8, 0.9, 0.8, 0, 0.0, 0.5)),
        5 => spring(rate),
        6 => shaped_noise(rate, index, 1.6, |travel| {
            if travel < 0.95 {
                (travel / 0.95).powi(2)
            } else {
                (1.0 - travel) / 0.05
            }
        }),
        7 => shaped_noise(rate, index, 0.35, |travel| {
            if travel < 0.9 {
                1.0
            } else {
                (1.0 - travel) / 0.1
            }
        }),
        8 => modes(
            rate,
            0.06,
            &[
                (95.0, 0.020, 1.0),
                (1_750.0, 0.006, 0.7),
                (3_300.0, 0.004, 0.5),
                (650.0, 0.010, 0.4),
            ],
        ),
        9 => modes(
            rate,
            1.6,
            &[
                (420.0, 1.2, 1.0),
                (1_160.0, 0.9, 0.8),
                (2_270.0, 0.7, 0.6),
                (3_750.0, 0.5, 0.5),
                (5_600.0, 0.35, 0.35),
                (7_830.0, 0.25, 0.25),
            ],
        ),
        _ => taps(rate),
    };
    impulse.normalise(rate);
    impulse
}

/// Seeded noise for impulse `index`, side `side`.
fn noise(index: usize, side: usize) -> crate::rng::Stream {
    let domain = format!("convolve/generated/{index}/{side}");
    crate::rng::stream(0x0000_C04E_017E, &domain)
}

/// A room, a hall or a plate: three bands of noise each decaying at its own rate, a build-up,
/// and early reflections.
fn noise_space(rate: f64, index: usize, space: Space) -> Impulse {
    let longest = space.seconds * space.low.max(1.0).max(space.high);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let length = ((longest * 1.1 * rate) as usize).clamp(1, max_taps(rate));
    let decay = |seconds: f64| -6.907_755_278_982_137 / (seconds * rate);
    let rates = [
        decay(space.seconds * space.low),
        decay(space.seconds),
        decay(space.seconds * space.high),
    ];
    let mut sides = [Vec::with_capacity(length), Vec::with_capacity(length)];
    for (side, out) in sides.iter_mut().enumerate() {
        let mut draw = noise(index, side);
        let mut low = crate::filter::LinkwitzRiley::new(400.0, 1, rate);
        let mut high = crate::filter::LinkwitzRiley::new(4_000.0_f64.min(0.4 * rate), 1, rate);
        let build = (space.build_ms / 1_000.0 * rate).max(1.0);
        for at in 0..length {
            #[allow(clippy::cast_precision_loss)]
            let t = at as f64;
            let white = draw.bipolar();
            let (bottom, rest) = low.split(white);
            let (middle, top) = high.split(rest);
            let tail = bottom * (rates[0] * t).exp()
                + middle * (rates[1] * t).exp()
                + top * (rates[2] * t).exp();
            out.push(tail * (1.0 - (-t / build).exp()));
        }
        // Early reflections: sparse taps, louder first, alternating in sign.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let span = ((space.early_ms / 1_000.0) * rate) as u64;
        for reflection in 0..space.early {
            let at = usize::try_from(draw.below(span.max(1))).unwrap_or(0);
            if at < out.len() {
                #[allow(clippy::cast_precision_loss)]
                let travel = reflection as f64 / space.early.max(1) as f64;
                let sign = if draw.unit() < 0.5 { -1.0 } else { 1.0 };
                out[at] += sign * 4.0 * (1.0 - 0.7 * travel);
            }
        }
    }
    let [left, right] = sides;
    Impulse::new(left, right).unwrap_or_else(|| unit(rate))
}

/// Noise under an envelope of its travel `0 ..= 1`, `seconds` long.
fn shaped_noise(rate: f64, index: usize, seconds: f64, envelope: fn(f64) -> f64) -> Impulse {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let length = ((seconds * rate) as usize).clamp(2, max_taps(rate));
    let mut sides = [Vec::with_capacity(length), Vec::with_capacity(length)];
    for (side, out) in sides.iter_mut().enumerate() {
        let mut draw = noise(index, side);
        let mut tone = crate::filter::OnePole::new(9_000.0_f64.min(0.4 * rate), rate);
        for at in 0..length {
            #[allow(clippy::cast_precision_loss)]
            let travel = at as f64 / (length - 1) as f64;
            out.push(tone.process(draw.bipolar()) * envelope(travel));
        }
    }
    let [left, right] = sides;
    Impulse::new(left, right).unwrap_or_else(|| unit(rate))
}

/// A sum of damped modes `(hertz, seconds to −60 dB, level)`, `seconds` long; the right side's
/// phases turned so the two sides differ.
fn modes(rate: f64, seconds: f64, list: &[(f64, f64, f64)]) -> Impulse {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let length = ((seconds * rate) as usize).clamp(2, max_taps(rate));
    let mut sides = [vec![0.0; length], vec![0.0; length]];
    for (side, out) in sides.iter_mut().enumerate() {
        for (number, (hz, decay, level)) in list.iter().enumerate() {
            if *hz >= 0.45 * rate {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let phase = side as f64 * 0.7 * (number as f64 + 1.0);
            let omega = core::f64::consts::TAU * hz / rate;
            let fall = -6.907_755_278_982_137 / (decay * rate);
            for (at, slot) in out.iter_mut().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let t = at as f64;
                *slot += level * (fall * t).exp() * (omega * t + phase).sin();
            }
        }
    }
    let [left, right] = sides;
    Impulse::new(left, right).unwrap_or_else(|| unit(rate))
}

/// A coiled spring: a click dispersed through a chain of all-passes into a falling chirp, and
/// again at each trip along the coil, quieter each time.
fn spring(rate: f64) -> Impulse {
    let seconds = 2.2;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let length = ((seconds * rate) as usize).clamp(2, max_taps(rate));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let trip = ((0.037 * rate) as usize).max(1);
    let fall = -6.907_755_278_982_137 / (seconds * 0.9 * rate);
    let mut sides = [Vec::with_capacity(length), Vec::with_capacity(length)];
    for (side, out) in sides.iter_mut().enumerate() {
        let mut chain =
            crate::filter::Dispersion::new(80, 0.62 + 0.02 * f64::from(u8::from(side == 1)));
        let mut tone = crate::filter::OnePole::new(5_000.0_f64.min(0.4 * rate), rate);
        let offset = side * trip / 3;
        for at in 0..length {
            let click = if at >= offset && (at - offset).is_multiple_of(trip) {
                #[allow(clippy::cast_precision_loss)]
                let lap = ((at - offset) / trip) as f64;
                if lap % 2.0 < 1.0 {
                    1.0
                } else {
                    -0.8
                }
            } else {
                0.0
            };
            #[allow(clippy::cast_precision_loss)]
            let t = at as f64;
            out.push(tone.process(chain.process(click)) * (fall * t).exp());
        }
    }
    let [left, right] = sides;
    Impulse::new(left, right).unwrap_or_else(|| unit(rate))
}

/// Six echoes a quarter-second apart, each a short diffused burst, each quieter.
fn taps(rate: f64) -> Impulse {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let gap = ((0.25 * rate) as usize).max(1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let burst = ((0.006 * rate) as usize).max(1);
    let length = (gap * 6).min(max_taps(rate));
    let mut sides = [vec![0.0; length], vec![0.0; length]];
    for (side, out) in sides.iter_mut().enumerate() {
        let mut draw = noise(GENERATED.len() - 1, side);
        let mut level = 1.0;
        for echo in 0..6 {
            // ⚠ The sides alternate which one leads, so the echoes cross the stereo field.
            let start = echo * gap + if (echo + side) % 2 == 0 { 0 } else { gap / 8 };
            for at in 0..burst {
                if let Some(slot) = out.get_mut(start + at) {
                    #[allow(clippy::cast_precision_loss)]
                    let fade = 1.0 - at as f64 / burst as f64;
                    *slot += level * draw.bipolar() * fade;
                }
            }
            level *= 0.6;
        }
    }
    let [left, right] = sides;
    Impulse::new(left, right).unwrap_or_else(|| unit(rate))
}

/// One tap of one: the impulse that changes nothing.
fn unit(_rate: f64) -> Impulse {
    Impulse {
        left: vec![1.0],
        right: vec![1.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The direct convolution, the slow way, as the reference.
    fn direct(signal: &[f64], taps: &[f64]) -> Vec<f64> {
        (0..signal.len())
            .map(|n| {
                taps.iter()
                    .enumerate()
                    .take(n + 1)
                    .map(|(k, tap)| tap * signal[n - k])
                    .sum()
            })
            .collect()
    }

    fn seeded(length: usize, domain: &str) -> Vec<f64> {
        let mut draw = crate::rng::stream(5, domain);
        (0..length).map(|_| draw.bipolar()).collect()
    }

    fn run(
        convolver: &mut Convolver,
        left: &[f64],
        right: &[f64],
        block: usize,
    ) -> (Vec<f64>, Vec<f64>) {
        let (mut l, mut r) = (left.to_vec(), right.to_vec());
        let mut at = 0;
        while at < l.len() {
            let to = (at + block).min(l.len());
            convolver.process(&mut l[at..to], &mut r[at..to]);
            at = to;
        }
        (l, r)
    }

    #[test]
    fn a_long_impulse_is_the_direct_convolution_at_zero_latency() {
        // ⛔ Every tier and both sides, at every boundary: lengths either side of the head, the
        // small tier's end and a large partition, in blocks that never line up with either.
        for length in [1, 2, 127, 128, 129, 300, 2_047, 2_048, 2_049, 7_000] {
            let left_taps = seeded(length, "left");
            let right_taps = seeded(length, "right");
            let impulse = Impulse::new(left_taps.clone(), right_taps.clone()).expect("taps");
            let input_left = seeded(12_000, "input-left");
            let input_right = seeded(12_000, "input-right");
            let want_left = direct(&input_left, &left_taps);
            let want_right = direct(&input_right, &right_taps);
            for block in [1, 61, 480, 4_096] {
                let mut convolver = Convolver::new(&impulse);
                let (out_left, out_right) = run(&mut convolver, &input_left, &input_right, block);
                let worst = out_left
                    .iter()
                    .zip(&want_left)
                    .chain(out_right.iter().zip(&want_right))
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0_f64, f64::max);
                assert!(
                    worst < 1e-10,
                    "{length} taps, blocks of {block}: off by {worst}"
                );
            }
        }
    }

    /// ⛔ TASK-655: **the head run a piece at a time is the head run a sample at a time, to the
    /// bit** — the old per-sample sum written out here (each output from zero, its taps in order,
    /// the newest last), against the convolver in pieces that never line up with [`HEAD`].
    #[test]
    fn the_head_by_the_piece_is_the_head_by_the_sample_to_the_bit() {
        for length in [1, 77, HEAD] {
            let taps = seeded(length, "head-left");
            let impulse = Impulse::new(taps.clone(), taps.clone()).expect("taps");
            let input = seeded(5_000, "head-input");
            let reversed: Vec<f64> = taps.iter().rev().copied().collect();
            let want: Vec<f64> = (0..input.len())
                .map(|n| {
                    let mut sum = 0.0;
                    for (at, tap) in reversed.iter().enumerate() {
                        let back = length - 1 - at;
                        let x = if n >= back { input[n - back] } else { 0.0 };
                        sum += tap * x;
                    }
                    sum
                })
                .collect();
            for block in [1, 61, 128, 480] {
                let mut convolver = Convolver::new(&impulse);
                let (out, _) = run(&mut convolver, &input, &input, block);
                for (n, (got, wanted)) in out.iter().zip(&want).enumerate() {
                    assert_eq!(
                        got.to_bits(),
                        wanted.to_bits(),
                        "{length} taps, blocks of {block}, frame {n}"
                    );
                }
            }
        }
    }

    #[test]
    fn one_tap_of_one_changes_nothing_and_silence_stays_silent() {
        let impulse = Impulse::mono(vec![1.0]).expect("a tap");
        let mut convolver = Convolver::new(&impulse);
        let input = seeded(1_000, "one");
        let (left, right) = run(&mut convolver, &input, &input, 64);
        assert_eq!(left, input);
        assert_eq!(right, input);
        assert!(
            Impulse::mono(vec![0.0; 100]).is_none(),
            "a silent impulse is refused"
        );
        assert!(Impulse::new(Vec::new(), Vec::new()).is_none());
        let mut nothing = Convolver::default();
        let (mut l, mut r) = (vec![1.0; 8], vec![1.0; 8]);
        nothing.process(&mut l, &mut r);
        assert_eq!((l, r), (vec![0.0; 8], vec![0.0; 8]));
        // A non-finite input is silence in, never a poisoned history.
        let mut guarded = Convolver::new(&generated(0, 48_000.0));
        let (mut l, mut r) = (vec![f64::NAN; 300], vec![f64::INFINITY; 300]);
        guarded.process(&mut l, &mut r);
        assert!(l.iter().chain(&r).all(|x| *x == 0.0));
    }

    #[test]
    fn every_generated_impulse_is_finite_normalised_and_the_same_every_time() {
        for (index, name) in GENERATED.iter().enumerate() {
            let impulse = generated(index, 48_000.0);
            assert!(impulse.len() > 64, "{name}");
            assert!(impulse.len() <= max_taps(48_000.0), "{name}");
            // ⛔ Normalised to a programme (the level test below is its proof on music).
            let plan = fft::Plan::new(impulse.len().max(PROGRAMME_POINTS));
            let power = (programme_power(impulse.left(), 48_000.0, &plan)
                + programme_power(impulse.right(), 48_000.0, &plan))
                / 2.0;
            assert!((power - 1.0).abs() < 1e-9, "{name}: {power}");
            assert!(impulse.left().iter().all(|t| t.is_finite()), "{name}");
            assert_ne!(impulse.left(), impulse.right(), "{name}: the sides are one");
            assert_eq!(
                impulse,
                generated(index, 48_000.0),
                "{name} changed between runs"
            );
        }
        assert_eq!(generated(999, 48_000.0), generated(0, 48_000.0));
    }

    /// Seeded pink noise (equal energy per octave, as music's long-term spectrum falls), by
    /// Paul Kellett's filter on white noise.
    fn pink(length: usize, domain: &str) -> Vec<f64> {
        let mut draw = crate::rng::stream(7, domain);
        let mut b = [0.0_f64; 7];
        (0..length)
            .map(|_| {
                let white = draw.bipolar();
                b[0] = 0.998_86 * b[0] + white * 0.055_517_9;
                b[1] = 0.993_32 * b[1] + white * 0.075_075_9;
                b[2] = 0.969_00 * b[2] + white * 0.153_852_0;
                b[3] = 0.866_50 * b[3] + white * 0.310_485_6;
                b[4] = 0.550_00 * b[4] + white * 0.532_952_2;
                b[5] = -0.761_6 * b[5] - white * 0.016_898_0;
                let out = b.iter().sum::<f64>() + white * 0.536_2;
                b[6] = white * 0.115_926;
                out
            })
            .collect()
    }

    #[test]
    fn every_generated_impulse_plays_music_at_the_level_it_came_in() {
        // ⛔ presets-m13-c's finding: normalised to white noise's energy, the Speaker Box played
        // music ~19 dB hot, so moving the Saturator's pad between corners (or the rack's
        // Impulse between rooms) jumped the level by tens of dB. Pink noise for music, its
        // steady state measured once the longest tail is full.
        let rate = 48_000.0;
        let mut levels = Vec::new();
        for (index, name) in GENERATED.iter().enumerate() {
            let impulse = generated(index, rate);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let measured = (3.0 * rate) as usize;
            let length = impulse.len() + measured;
            let (left, right) = (pink(length, "left"), pink(length, "right"));
            let (out_left, out_right) = run(&mut Convolver::new(&impulse), &left, &right, 4_096);
            let power = |side: &[f64]| {
                #[allow(clippy::cast_precision_loss)]
                let count = measured as f64;
                side[impulse.len()..].iter().map(|s| s * s).sum::<f64>() / count
            };
            let into = power(&left) + power(&right);
            let out = power(&out_left) + power(&out_right);
            levels.push((*name, 10.0 * (out / into).log10()));
        }
        let shown: Vec<String> = levels
            .iter()
            .map(|(name, db)| format!("{name} {db:+.1} dB"))
            .collect();
        assert!(levels.iter().all(|(_, db)| db.abs() <= 3.0), "{shown:?}");
    }

    #[test]
    fn the_shaping_does_what_it_says() {
        let rate = 48_000.0;
        let hall = generated(2, rate);
        // Stretch: twice as long, half as long.
        assert!(
            (hall.stretched(2.0, MAX_TAPS).len() as f64 / hall.len() as f64 - 2.0).abs() < 0.01
        );
        assert!(
            (hall.stretched(0.5, MAX_TAPS).len() as f64 / hall.len() as f64 - 0.5).abs() < 0.01
        );
        assert_eq!(hall.stretched(1.0, MAX_TAPS), hall);
        // A fade in starts at silence.
        let mut faded = hall.clone();
        faded.fade_in(4_800);
        assert_eq!(faded.left()[0], 0.0);
        assert_eq!(faded.left()[5_000], hall.left()[5_000]);
        // Shortened: a quarter of the length, ending at silence.
        let mut short = hall.clone();
        short.shorten(0.25);
        assert!((short.len() as f64 / hall.len() as f64 - 0.25).abs() < 0.001);
        assert!(short.left().last().expect("taps").abs() < 1e-3);
        // Damping: the late taps lose their top; the first is untouched in level.
        let mut damped = hall.clone();
        damped.damp(1.0, rate);
        let late = |impulse: &Impulse| {
            let from = impulse.len() * 3 / 4;
            let diff: f64 = impulse.left()[from..]
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).powi(2))
                .sum();
            let level: f64 = impulse.left()[from..].iter().map(|t| t * t).sum();
            diff / level
        };
        assert!(
            late(&damped) < 0.2 * late(&hall),
            "damping left the tail bright"
        );
    }

    #[test]
    fn minimum_phase_keeps_the_magnitude_and_moves_the_energy_first() {
        // A linear-phase pulse (a symmetric windowed sinc) peaks in its middle; minimum phase
        // peaks at once, with the same magnitude response.
        let taps: Vec<f64> = (0..255)
            .map(|n| {
                let x = f64::from(n) - 127.0;
                let sinc = if x == 0.0 {
                    1.0
                } else {
                    (0.3 * core::f64::consts::PI * x).sin() / (core::f64::consts::PI * x)
                };
                let window = 0.5 - 0.5 * (core::f64::consts::TAU * f64::from(n) / 254.0).cos();
                sinc * window
            })
            .collect();
        let mut impulse = Impulse::mono(taps.clone()).expect("taps");
        impulse.minimum_phase();
        let peak = impulse
            .left()
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map_or(0, |(at, _)| at);
        assert!(peak < 20, "the minimum-phase peak is at {peak}");
        let spectrum = |taps: &[f64]| -> Vec<f64> {
            let mut data: Vec<Complex> = taps
                .iter()
                .map(|t| Complex::new(*t, 0.0))
                .chain(core::iter::repeat(Complex::ZERO))
                .take(4_096)
                .collect();
            fft::transform(&mut data);
            data.iter().take(1_200).map(|bin| bin.abs()).collect()
        };
        let (before, after) = (spectrum(&taps), spectrum(impulse.left()));
        let top = before.iter().copied().fold(0.0_f64, f64::max);
        for (a, b) in before.iter().zip(&after) {
            if *a > 0.05 * top {
                assert!((20.0 * (b / a).log10()).abs() < 0.2, "{a} against {b}");
            }
        }
    }

    #[test]
    fn a_producers_file_is_bounded_and_a_silent_one_refused() {
        use std::sync::Arc;
        let silent = Arc::new(SampleData::silent(1_000, 48_000.0));
        assert!(Impulse::from_sample(&silent, 48_000.0).is_none());
        let long: Vec<f32> = (0..(MAX_TAPS + 5_000))
            .map(|n| if n % 7 == 0 { 0.5 } else { 0.0 })
            .collect();
        let file = Arc::new(SampleData::from_lanes(long.clone(), long, 96_000.0));
        let impulse = Impulse::from_sample(&file, 96_000.0).expect("taps");
        assert!(impulse.len() <= max_taps(96_000.0));
        // At another rate it is resampled once to the session's.
        let short: Vec<f32> = vec![0.0, 1.0, 0.0, 0.0];
        let file = Arc::new(SampleData::from_lanes(short.clone(), short, 24_000.0));
        let impulse = Impulse::from_sample(&file, 48_000.0).expect("taps");
        assert!(impulse.len() >= 6, "{}", impulse.len());
    }

    /// ⚠ **What a long impulse costs**, printed (`--ignored --nocapture`): a measurement for the
    /// budget tasks (TASK-636/655/675), not a gate — a clock on a shared machine is not one. Each
    /// figure is the least of five passes, per 128-frame block at 48 kHz.
    #[test]
    #[ignore = "a measurement, read by hand"]
    fn what_a_long_impulse_costs() {
        let block = 128;
        let frames = 48_000 * 4;
        let input_left = seeded(frames, "cost-left");
        let input_right = seeded(frames, "cost-right");
        for seconds in [0.5_f64, 2.0, 8.0] {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let taps = (seconds * 48_000.0) as usize;
            let impulse = Impulse::new(seeded(taps, "cost-ir-left"), seeded(taps, "cost-ir-right"))
                .expect("taps");
            let mut best = f64::INFINITY;
            for _ in 0..5 {
                let mut convolver = Convolver::new(&impulse);
                let started = std::time::Instant::now();
                let _ = run(&mut convolver, &input_left, &input_right, block);
                best = best.min(started.elapsed().as_secs_f64());
            }
            #[allow(clippy::cast_precision_loss)]
            let per_block = best * 1e6 / (frames / block) as f64;
            println!(
                "a {seconds} s stereo impulse: {per_block:.2} µs a 128-frame block ({:.2} % of it)",
                100.0 * per_block / (1e6 * 128.0 / 48_000.0)
            );
        }
    }
}
