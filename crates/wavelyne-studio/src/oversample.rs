//! The 4× oversampler a nonlinear processor runs inside (the saturation): the rate doubled twice
//! on the way up and halved twice on the way down, so the harmonics a curve makes above the
//! host's Nyquist are filtered away instead of folding back into the band as aliases.
//!
//! **The filters.** Each of the two stages is a linear-phase half-band FIR: a Kaiser-windowed
//! sinc whose cut-off is a quarter of the doubled rate, designed in [`Oversampler::new`]. In a
//! half-band filter every other tap is zero but the centre one, which is ½. Going up, the odd
//! output phase is then a pure delay and only the even one is filtered; going down, only one
//! input phase is filtered and the other is only delayed — half a plain FIR's work.
//!
//! **The band plan**, with `R` the host's rate:
//!
//! - the first stage (R ↔ 2R), 135 taps: flat to 0.4535 R (20 kHz at 44.1 kHz, within
//!   0.0003 dB) and at least 96 dB down from 0.5465 R, so nothing folds under 0.4535 R when the
//!   rate is halved back;
//! - the second stage (2R ↔ 4R), 31 taps: flat to the same 0.4535 R and at least 103 dB down
//!   from 1.4535 R — the band that would fold into what the first stage keeps.
//!
//! **Latency: [`LATENCY`] host samples (74), a whole number.** A stage's round trip (up, then
//! down) delays the sound by its filter's length less one at the doubled rate: 134 samples at
//! 2R, 67 host samples, for the first; 30 samples at 4R, 15 at 2R, for the second — half a host
//! sample short of whole. So the first stage's way down keeps the odd samples of the doubled
//! rate rather than the even ones, taking that half sample back: 67 + 7 = 74, and a dry path
//! delayed by [`LATENCY`] lines up with the round trip sample for sample.
//!
//! ⛔ [`Oversampler::new`] allocates every buffer; [`Oversampler::up`] and
//! [`Oversampler::down`] never allocate, take any length (longer than `max_block` in chunks)
//! and give the same bits whatever the chunks.

/// How many times the host's rate the oversampled stretch runs at.
pub const FACTOR: usize = 4;

/// Each stage's half-length `K` (a filter of `4K − 1` taps, `2K` of them non-zero but the
/// centre) and its Kaiser `β`, from the host's rate up — the band plan of the module's doc.
const DESIGNS: [(usize, f64); 2] = [(34, 9.7), (8, 10.7)];

/// The round trip's delay, in host samples: the first stage's `2K − 1`, plus the second's
/// `(2K − 1) / 2` less the half sample the first stage's odd phase takes back.
pub const LATENCY: usize = 2 * DESIGNS[0].0 + DESIGNS[1].0 - 2;

/// The modified Bessel function of the first kind, order zero, by its series.
fn bessel_i0(x: f64) -> f64 {
    let quarter = x * x / 4.0;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1.0;
    while term > 1e-21 * sum {
        term *= quarter / (k * k);
        sum += term;
        k += 1.0;
    }
    sum
}

/// The `2K` non-zero taps but the centre of a half-band filter of `4K − 1` taps: the
/// even-indexed ones, `h[c + d] = sin(πd/2) / (πd)` at the odd offsets `d` from the centre `c`,
/// Kaiser-windowed and scaled to sum to exactly ½ (with the centre's ½, a unit gain at DC).
/// `sin(πd/2)` for odd `d = 2(m − K) + 1` is `(−1)^(m − K)`, written as such: pure arithmetic.
#[allow(clippy::cast_precision_loss)]
fn design(k: usize, beta: f64) -> Vec<f64> {
    let centre = (2 * k - 1) as f64;
    let mut taps: Vec<f64> = (0..2 * k)
        .map(|m| {
            let d = (2 * m) as f64 - centre;
            let sign = if (m + k).is_multiple_of(2) { 1.0 } else { -1.0 };
            let r = d / centre;
            sign / (std::f64::consts::PI * d) * bessel_i0(beta * (1.0 - r * r).sqrt())
                / bessel_i0(beta)
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    for tap in &mut taps {
        *tap *= 0.5 / sum;
    }
    taps
}

/// A symmetric filter's output over `window` (oldest first) from the first half of its taps,
/// `half`: `Σ half[m] · (window[m] + window[last − m])`, each tap multiplied once, in four
/// running sums always added in the same order.
#[inline]
fn dot(half: &[f32], window: &[f32]) -> f32 {
    let last = window.len() - 1;
    let mut sums = [0.0f32; 4];
    for (m, h) in half.iter().enumerate() {
        sums[m % 4] += h * (window[m] + window[last - m]);
    }
    (sums[0] + sums[1]) + (sums[2] + sums[3])
}

/// One half-band stage: its taps and the histories it keeps, each followed by room for a whole
/// chunk.
#[derive(Clone, Debug)]
struct HalfBand {
    /// The first `K` of the `2K` non-zero taps (symmetric: the rest are these backwards).
    half: Vec<f32>,
    /// The same, doubled: upsampling's gain of two, made once.
    up_half: Vec<f32>,
    k: usize,
    /// Which phase of the higher rate the way down keeps: 0 the even samples, 1 the odd.
    phase: usize,
    /// Upsampling: the last `2K − 1` inputs, then the chunk.
    up: Vec<f32>,
    /// Downsampling: the last `2K − 1` samples of the phase run through the taps, then the
    /// chunk's.
    filtered: Vec<f32>,
    /// Downsampling: the last `K − phase` samples of the other phase (the centre tap's, only
    /// delayed), then the chunk's.
    centre: Vec<f32>,
}

impl HalfBand {
    /// A stage whose lower rate's chunks are at most `chunk` samples.
    #[allow(clippy::cast_possible_truncation)]
    fn new(k: usize, beta: f64, phase: usize, chunk: usize) -> Self {
        let history = 2 * k - 1;
        let half: Vec<f32> = design(k, beta)[..k].iter().map(|&h| h as f32).collect();
        Self {
            up_half: half.iter().map(|h| 2.0 * h).collect(),
            half,
            k,
            phase,
            up: vec![0.0; history + chunk],
            filtered: vec![0.0; history + chunk],
            centre: vec![0.0; k - phase + chunk],
        }
    }

    fn reset(&mut self) {
        self.up.fill(0.0);
        self.filtered.fill(0.0);
        self.centre.fill(0.0);
    }

    /// `input` (at most a chunk) at twice the rate into `output`, twice as long: the even phase
    /// `2·Σ h[2i]·x[n − i]`, the odd phase `x[n − (K − 1)]`.
    fn up(&mut self, input: &[f32], output: &mut [f32]) {
        let n = input.len();
        let history = 2 * self.k - 1;
        self.up[history..history + n].copy_from_slice(input);
        for (i, pair) in output.chunks_exact_mut(2).enumerate() {
            pair[0] = dot(&self.up_half, &self.up[i..=i + history]);
            pair[1] = self.up[i + self.k];
        }
        self.up.copy_within(n..n + history, 0);
    }

    /// `input` at half the rate into `output` (half as long, at most a chunk): the kept phase's
    /// `Σ h[2i]·filtered[n − i] + ½·centre[n − (K − phase)]`. Phase 0 filters the even input
    /// samples; phase 1 the odd ones, which keeps the odd outputs of the full-rate filter.
    fn down(&mut self, input: &[f32], output: &mut [f32]) {
        let n = output.len();
        let history = 2 * self.k - 1;
        let delay = self.k - self.phase;
        for (i, pair) in input.chunks_exact(2).take(n).enumerate() {
            self.filtered[history + i] = pair[self.phase];
            self.centre[delay + i] = pair[1 - self.phase];
        }
        for (i, y) in output.iter_mut().enumerate() {
            *y = dot(&self.half, &self.filtered[i..=i + history]) + 0.5 * self.centre[i];
        }
        self.filtered.copy_within(n..n + history, 0);
        self.centre.copy_within(n..n + delay, 0);
    }
}

/// One channel's 4× oversampler: up, run something at four times the rate, down.
#[derive(Clone, Debug)]
pub struct Oversampler {
    /// From the host's rate up.
    stages: [HalfBand; 2],
    /// A chunk at twice the host's rate, between the stages.
    mid: Vec<f32>,
    /// The longest stretch at the host's rate taken in one go.
    chunk: usize,
}

impl Oversampler {
    /// Built for chunks of up to `max_block` host samples (longer calls are taken in chunks).
    /// ⚠ Allocates: never on the audio thread.
    pub fn new(max_block: usize) -> Self {
        let chunk = max_block.max(1);
        let [(k1, beta1), (k2, beta2)] = DESIGNS;
        Self {
            // The first stage's way down keeps the odd phase: the module's whole-sample latency.
            stages: [
                HalfBand::new(k1, beta1, 1, chunk),
                HalfBand::new(k2, beta2, 0, 2 * chunk),
            ],
            mid: vec![0.0; 2 * chunk],
            chunk,
        }
    }

    /// The round trip's delay in host samples: [`LATENCY`].
    pub fn latency(&self) -> usize {
        LATENCY
    }

    /// Forget every sample held. Never allocates.
    pub fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
    }

    /// `input` at four times its rate into `out`: `min(input.len(), out.len() / 4)` host samples
    /// taken, `out[..4 · that]` written.
    pub fn up(&mut self, input: &[f32], out: &mut [f32]) {
        let n = input.len().min(out.len() / FACTOR);
        let mut start = 0;
        while start < n {
            let len = (n - start).min(self.chunk);
            let mid = &mut self.mid[..2 * len];
            self.stages[0].up(&input[start..start + len], mid);
            self.stages[1].up(mid, &mut out[FACTOR * start..FACTOR * (start + len)]);
            start += len;
        }
    }

    /// `input` at four times the host's rate back down into `out`: `min(out.len(),
    /// input.len() / 4)` host samples written.
    pub fn down(&mut self, input: &[f32], out: &mut [f32]) {
        let n = out.len().min(input.len() / FACTOR);
        let mut start = 0;
        while start < n {
            let len = (n - start).min(self.chunk);
            let mid = &mut self.mid[..2 * len];
            self.stages[1].down(&input[FACTOR * start..FACTOR * (start + len)], mid);
            self.stages[0].down(mid, &mut out[start..start + len]);
            start += len;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `amplitude · sin(2π · hz · n / rate)`, its phase reduced first so long runs stay exact.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn sine(hz: u32, rate: u32, amplitude: f64, len: usize) -> Vec<f32> {
        (0..len)
            .map(|n| {
                let cycle = (u64::from(hz) * n as u64) % u64::from(rate);
                let phase = cycle as f64 / f64::from(rate);
                (amplitude * (2.0 * std::f64::consts::PI * phase).sin()) as f32
            })
            .collect()
    }

    /// `input` up and straight back down, in blocks of the sizes given (cycled), through an
    /// oversampler built for `max_block`.
    fn round_trip(input: &[f32], max_block: usize, blocks: &[usize]) -> Vec<f32> {
        let mut over = Oversampler::new(max_block);
        let mut out = vec![0.0; input.len()];
        let mut high = vec![0.0; FACTOR * blocks.iter().max().unwrap()];
        let mut start = 0;
        for &block in blocks.iter().cycle() {
            if start >= input.len() {
                break;
            }
            let len = block.min(input.len() - start);
            let high = &mut high[..FACTOR * len];
            over.up(&input[start..start + len], high);
            over.down(high, &mut out[start..start + len]);
            start += len;
        }
        out
    }

    /// A half-band's amplitude at `f` (cycles per sample at its higher rate), from all `2K`
    /// non-zero taps as the stage runs them (in `f32`).
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn amplitude(taps: &[f64], f: f64) -> f64 {
        let centre = (taps.len() - 1) as f64;
        0.5 + taps
            .iter()
            .enumerate()
            .map(|(m, &t)| {
                let t = f64::from(t as f32);
                t * (2.0 * std::f64::consts::PI * f * (2.0 * m as f64 - centre)).cos()
            })
            .sum::<f64>()
    }

    #[test]
    fn each_stage_keeps_its_band_and_stops_what_would_fold_into_it() {
        // (passband edge, stopband edge) at each stage's higher rate: 0.4535 R kept, and from
        // 0.5465 R (first stage) and 1.4535 R (second) stopped — the module's band plan.
        let edges = [(0.2268, 0.2732), (0.1134, 0.3634)];
        for (i, (&(k, beta), (pass, stop))) in DESIGNS.iter().zip(edges).enumerate() {
            let taps = design(k, beta);
            let mut ripple = 0.0f64;
            let mut floor = f64::NEG_INFINITY;
            for step in 0..=2000 {
                let t = f64::from(step) / 2000.0;
                ripple = ripple.max((20.0 * amplitude(&taps, pass * t).abs().log10()).abs());
                let f = stop + (0.5 - stop) * t;
                floor = floor.max(20.0 * amplitude(&taps, f).abs().log10());
            }
            assert!(ripple < 0.001, "stage {i}: passband ripple {ripple} dB");
            assert!(floor < -90.0, "stage {i}: stopband only {floor:.1} dB down");
        }
    }

    #[test]
    fn a_1_khz_sine_comes_back_delayed_by_the_latency_within_minus_80_db() {
        for rate in [44_100, 48_000] {
            let x = sine(1_000, rate, 0.5, 24_000);
            // Blocks shorter than, equal to and longer than the oversampler's chunk.
            let y = round_trip(&x, 64, &[37, 64, 200, 1]);
            let worst = (2_000..x.len())
                .map(|n| (y[n] - x[n - LATENCY]).abs())
                .fold(0.0f32, f32::max);
            // −80 dB below the sine's amplitude.
            assert!(worst < 0.5e-4, "{rate} Hz: error {worst:e}");
        }
    }

    #[test]
    fn a_20_khz_sine_at_44_1_khz_loses_under_a_tenth_of_a_db() {
        let x = sine(20_000, 44_100, 0.5, 44_100);
        let y = round_trip(&x, 128, &[128]);
        let power = |s: &[f32]| s.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>();
        let window = 4_000..40_000;
        let shifted = window.start - LATENCY..window.end - LATENCY;
        let loss_db = 10.0 * (power(&y[window]) / power(&x[shifted])).log10();
        assert!(loss_db.abs() < 0.1, "{loss_db} dB");
    }

    #[test]
    fn silence_in_is_silence_out_even_after_a_reset() {
        let mut over = Oversampler::new(32);
        let mut high = vec![1.0; 4 * 100];
        let mut out = vec![1.0; 100];
        over.up(&[0.0; 100], &mut high);
        over.down(&high, &mut out);
        assert!(high.iter().chain(&out).all(|&v| v == 0.0));

        over.up(&sine(3_000, 48_000, 0.9, 100), &mut high);
        over.down(&high, &mut out);
        over.reset();
        over.up(&[0.0; 100], &mut high);
        over.down(&high, &mut out);
        assert!(high.iter().chain(&out).all(|&v| v == 0.0));
    }

    #[test]
    fn any_blocks_give_the_same_bits() {
        let x = sine(7_000, 48_000, 0.7, 3_000);
        let whole = round_trip(&x, 512, &[512]);
        let cases: [&[usize]; 3] = [&[1], &[7, 64, 300], &[33]];
        for blocks in cases {
            let y = round_trip(&x, 64, blocks);
            assert!(
                y.iter()
                    .zip(&whole)
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "{blocks:?}"
            );
        }
    }
}
