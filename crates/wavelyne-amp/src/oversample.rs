//! The oversampler around the amp's nonlinear stages: [`STAGES`] polyphase
//! half-band FIR stages, each doubling the rate on the way up and halving it
//! on the way down.
//!
//! A half-band filter (cut-off at a quarter of the doubled rate) has every
//! other tap zero but the centre one, which is ½. Upsampling, the output's odd
//! phase is then a pure delay and only its even phase is filtered; downsampling,
//! the even input phase is filtered and the odd one only delayed — half the
//! work of a plain FIR, and linear phase.
//!
//! **Where each stage's band edges sit**, with `R` the host's rate: the band
//! kept is everything under 0.4 R (19.2 kHz at 48 kHz). The first stage
//! (R ↔ 2R) passes to 0.4 R and stops from 0.6 R, so nothing folds under 0.4 R
//! on the last halving; what lands between 0.4 R and 0.5 R is above the
//! cabinet's low-pass, which takes it away. Each further stage only has to
//! stop what would fold into what the stage below it keeps, so its transition
//! is wider and its filter shorter. The taps are Kaiser-windowed sincs, about
//! 100 dB down in every stopband.

/// Rate doublings: 8× oversampling.
pub(crate) const STAGES: usize = 3;
/// The oversampling factor.
pub(crate) const FACTOR: usize = 1 << STAGES;

/// Each stage's half-length `K` (a filter of `4K − 1` taps, `2K` of them
/// non-zero but the centre) and its Kaiser `β`, from the host's rate up.
const DESIGNS: [(usize, f64); STAGES] = [(17, 10.0), (7, 10.0), (6, 10.0)];

/// ⛔ **The round trip's delay, in samples at the top rate** (TASK-379).
///
/// ▶ Each half-band filter is linear-phase, so it delays everything by its
/// centre: `2K − 1` samples at its higher rate, once on the way up and once on
/// the way down. A stage at `2^(i+1)` times the host's rate is `2^(STAGES−1−i)`
/// top-rate samples per sample of its own, so the trip is
/// `Σ 2·(2K − 1)·2^(STAGES−1−i)` — 264 + 52 + 22 = **338**, which is 42.25
/// samples at the host's rate whatever that rate is.
pub(crate) const DELAY_AT_TOP: usize = {
    let mut total = 0;
    let mut i = 0;
    while i < STAGES {
        total += (2 * (2 * DESIGNS[i].0 - 1)) << (STAGES - 1 - i);
        i += 1;
    }
    total
};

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

/// The non-zero taps of a half-band filter of `4k − 1` taps but its centre:
/// the even-indexed ones, `h[c + d] = sin(πd/2) / (πd)` for the odd offsets
/// `d` from the centre `c`, Kaiser-windowed and scaled to sum to exactly ½ (the
/// centre's ½ makes the whole a unit gain at DC, and the two phases balance, so
/// a constant leaves no image). `sin(πd/2)` for odd `d` is ±1, written as such:
/// the taps are pure arithmetic, the same bits on every machine.
fn design(k: usize, beta: f64) -> Vec<f64> {
    let centre = (2 * k - 1) as f64;
    let mut taps: Vec<f64> = (0..2 * k)
        .map(|m| {
            let d = (2 * m) as f64 - centre;
            // `d` is odd: sin(πd/2) = (−1)^((d − 1)/2).
            let sign = if (d as i64 - 1).rem_euclid(4) == 0 {
                1.0
            } else {
                -1.0
            };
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

/// A symmetric filter over `window` from its first half of taps, `half`: the
/// sum of `half[m] · (window[m] + window[last − m])` — each tap multiplied
/// once — in four running sums (so the adds need not wait for each other),
/// always added in the same order.
#[inline]
fn dot(half: &[f64], window: &[f64]) -> f64 {
    let last = window.len() - 1;
    let mut sums = [0.0; 4];
    for (m, h) in half.iter().enumerate() {
        sums[m % 4] += h * (window[m] + window[last - m]);
    }
    (sums[0] + sums[1]) + (sums[2] + sums[3])
}

/// One half-band stage: its taps and the three histories it keeps, each
/// followed by room for a whole chunk.
struct HalfBand {
    /// The first `K` of the `2K` non-zero taps but the centre (symmetric: the
    /// rest are these backwards).
    half: Vec<f64>,
    /// The same, doubled: upsampling's gain, made once.
    up_half: Vec<f64>,
    k: usize,
    /// Upsampling: the last `2K − 1` inputs, then the chunk.
    up: Vec<f64>,
    /// Downsampling: the last `2K − 1` even-phase inputs, then the chunk's.
    even: Vec<f64>,
    /// Downsampling: the last `K` odd-phase inputs, then the chunk's.
    odd: Vec<f64>,
}

impl HalfBand {
    /// A stage whose lower rate's chunks are at most `chunk` samples.
    fn new(k: usize, beta: f64, chunk: usize) -> Self {
        let history = 2 * k - 1;
        let half: Vec<f64> = design(k, beta)[..k].to_vec();
        Self {
            up_half: half.iter().map(|h| 2.0 * h).collect(),
            half,
            k,
            up: vec![0.0; history + chunk],
            even: vec![0.0; history + chunk],
            odd: vec![0.0; k + chunk],
        }
    }

    fn reset(&mut self) {
        self.up.fill(0.0);
        self.even.fill(0.0);
        self.odd.fill(0.0);
    }

    /// `input` at twice the rate into `output` (twice as long): the even phase
    /// `2·Σ h[2m]·x[n − m]`, the odd phase `x[n − (K − 1)]`.
    fn up(&mut self, input: &[f64], output: &mut [f64]) {
        let n = input.len();
        let history = 2 * self.k - 1;
        let delay = history - (self.k - 1);
        self.up[history..history + n].copy_from_slice(input);
        for (i, pair) in output.chunks_exact_mut(2).enumerate() {
            pair[0] = dot(&self.up_half, &self.up[i..=i + history]);
            pair[1] = self.up[i + delay];
        }
        self.up.copy_within(n..n + history, 0);
    }

    /// `input` at half the rate into `output` (half as long):
    /// `Σ h[2m]·even[n − m] + ½·odd[n − K]`.
    fn down(&mut self, input: &[f64], output: &mut [f64]) {
        let n = output.len();
        let history = 2 * self.k - 1;
        let k = self.k;
        for (i, pair) in input.chunks_exact(2).enumerate() {
            self.even[history + i] = pair[0];
            self.odd[k + i] = pair[1];
        }
        for (i, y) in output.iter_mut().enumerate() {
            *y = dot(&self.half, &self.even[i..=i + history]) + 0.5 * self.odd[i];
        }
        self.even.copy_within(n..n + history, 0);
        self.odd.copy_within(n..n + k, 0);
    }
}

/// The stages and a buffer at each raised rate.
pub(crate) struct Oversampler {
    stages: Vec<HalfBand>,
    /// `bufs[i]` holds a chunk at `2^(i + 1)` times the host's rate.
    ///
    /// ⚠ An array, not a `Vec`, so that "there is a first stage" is the type's
    /// to say: [`up`](Self::up) splits it with a pattern that cannot fail, where
    /// Handscore's `Vec` needed an `expect` (Phase M1, TASK-316).
    bufs: [Vec<f64>; STAGES],
}

impl Oversampler {
    /// For chunks of at most `chunk` samples at the host's rate.
    pub(crate) fn new(chunk: usize) -> Self {
        Self {
            stages: DESIGNS
                .iter()
                .enumerate()
                .map(|(i, &(k, beta))| HalfBand::new(k, beta, chunk << i))
                .collect(),
            bufs: std::array::from_fn(|i| vec![0.0; chunk << (i + 1)]),
        }
    }

    pub(crate) fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
    }

    /// `input` at [`FACTOR`] times its rate, in a buffer of the oversampler's.
    pub(crate) fn up(&mut self, input: &[f64]) -> &mut [f64] {
        let n = input.len();
        let [first, rest @ ..] = &mut self.bufs;
        self.stages[0].up(input, &mut first[..2 * n]);
        let mut below: &mut [f64] = &mut first[..2 * n];
        for (i, buf) in rest.iter_mut().enumerate() {
            let len = below.len() * 2;
            self.stages[i + 1].up(below, &mut buf[..len]);
            below = &mut buf[..len];
        }
        below
    }

    /// The top buffer's first `output.len() · FACTOR` samples back at the
    /// host's rate, into `output`.
    pub(crate) fn down(&mut self, output: &mut [f64]) {
        let n = output.len();
        for i in (1..STAGES).rev() {
            let (lower, upper) = self.bufs.split_at_mut(i);
            let len = n << i;
            self.stages[i].down(&upper[0][..2 * len], &mut lower[i - 1][..len]);
        }
        self.stages[0].down(&self.bufs[0][..2 * n], output);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A half-band's amplitude at `f` (cycles per sample at its higher rate).
    fn amplitude(taps: &[f64], f: f64) -> f64 {
        let centre = (taps.len() - 1) as f64;
        0.5 + taps
            .iter()
            .enumerate()
            .map(|(m, t)| t * (2.0 * std::f64::consts::PI * f * (2.0 * m as f64 - centre)).cos())
            .sum::<f64>()
    }

    /// ⛔ The latency the amp declares ([`crate::LATENCY`]) is the round
    /// trip's: an impulse taken up to the top rate and straight back down
    /// peaks exactly there (TASK-379).
    #[test]
    fn the_round_trip_peaks_at_the_declared_latency() {
        let n = 256;
        let mut over = Oversampler::new(n);
        let mut input = vec![0.0; n];
        input[0] = 1.0;
        over.up(&input);
        let mut out = vec![0.0; n];
        over.down(&mut out);
        let peak = out
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map(|(at, _)| at);
        assert_eq!(peak, Some(crate::LATENCY as usize), "{out:?}");
    }

    /// The fold in [`dot`] stands on it: each tap the same bits as its mirror.
    #[test]
    fn each_stage_is_symmetric_so_its_taps_fold() {
        for &(k, beta) in &DESIGNS {
            let taps = design(k, beta);
            for m in 0..k {
                assert_eq!(
                    taps[m].to_bits(),
                    taps[2 * k - 1 - m].to_bits(),
                    "K {k}, tap {m}"
                );
            }
        }
    }

    #[test]
    fn each_stage_keeps_its_band_and_stops_what_would_fold_into_it() {
        // (passband edge, stopband edge) at each stage's higher rate, from
        // the host's rate up: the module's band plan.
        let edges = [(0.2, 0.3), (0.1, 0.4), (0.075, 0.425)];
        for (i, (&(k, beta), (pass, stop))) in DESIGNS.iter().zip(edges).enumerate() {
            let taps = design(k, beta);
            let mut ripple = 0.0f64;
            let mut floor = f64::NEG_INFINITY;
            for step in 0..=1000 {
                let f = pass * f64::from(step) / 1000.0;
                ripple = ripple.max((20.0 * amplitude(&taps, f).abs().log10()).abs());
                let f = stop + (0.5 - stop) * f64::from(step) / 1000.0;
                floor = floor.max(20.0 * amplitude(&taps, f).abs().log10());
            }
            println!(
                "stage {i}: {} taps, passband ripple {ripple:.6} dB, stopband {floor:.1} dB",
                4 * k - 1
            );
            assert!(ripple < 0.001, "stage {i}: ripple {ripple} dB");
            assert!(floor < -98.0, "stage {i}: stopband {floor:.1} dB");
        }
    }
}
