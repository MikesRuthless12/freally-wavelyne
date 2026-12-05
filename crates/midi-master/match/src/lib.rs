//! `freally-match`: fit a sound's knobs to a target sound (Phase 6.7, TASK-242).
//!
//! A [`Target`] is a set of bounded knobs and a function that renders them.
//! [`fit`] searches the knobs for the render nearest a reference by
//! [`distance`]: a seeded CMA-ES (Hansen, *The CMA Evolution Strategy: A
//! Tutorial*, 2016, in its separable form: Ros & Hansen, 2008) does the wide
//! search, and Nelder–Mead (1965) polishes the best point it found.
//!
//! ⛔⛔ **The rules this crate keeps** (`docs/product-roadmap.md`, Phase 6.7):
//! - **Rebuilt from knobs (rule 1).** A fit returns knob values and nothing
//!   else; whatever renders them is the caller's own synthesizer. The reference
//!   is only ever compared against, never copied into an output.
//! - **The same input and seed give the same knobs, bit for bit (rule 7).** The
//!   random numbers are a seeded SplitMix64 stream; nothing reads a clock.
//! - **No AI (rule 7)**, and no dependency at all: both methods are written here.

/// Something whose knobs can be fitted: their bounds and a render.
pub trait Target {
    /// Each knob's `(low, high)`.
    fn bounds(&self) -> Vec<(f32, f32)>;
    /// The sound `knobs` make (each within its bounds), mono, at the rate the
    /// reference is compared at.
    fn render(&mut self, knobs: &[f32]) -> Vec<f32>;
}

/// What a fit found.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    /// The knobs, in the target's own units.
    pub knobs: Vec<f32>,
    /// Their render's [`distance`] from the reference.
    pub distance: f32,
    /// How many renders the search spent.
    pub renders: usize,
}

/// Fit `target`'s knobs to `reference` (at `rate`), spending about `budget`
/// renders: about four fifths on the CMA-ES, the rest on Nelder–Mead.
///
/// ⚠ **About, not at most** (found by the RC mark, 2026-11-12, and written down
/// rather than changed, because changing it changes every fit): the polish
/// always builds its first simplex — one render per knob — and its last step
/// can shrink the whole simplex, so a fit can spend up to one more than the
/// knob count past `budget`. [`Fit::renders`] is what it spent.
///
/// `start`, when given, is a first guess in the target's units (a factory
/// patch, say); otherwise the search starts in the middle of every bound.
#[allow(
    clippy::needless_range_loop,
    reason = "the CMA-ES updates several vectors per dimension at once; indexed reads as the paper does"
)]
pub fn fit(
    target: &mut dyn Target,
    reference: &[f32],
    rate: f32,
    seed: u64,
    budget: usize,
    start: Option<&[f32]>,
) -> Fit {
    let bounds = target.bounds();
    let n = bounds.len();
    let to_units = |unit: &[f64]| -> Vec<f32> {
        unit.iter()
            .zip(&bounds)
            .map(|(u, (lo, hi))| lo + (hi - lo) * u.clamp(0.0, 1.0) as f32)
            .collect()
    };
    let mut renders = 0usize;
    let mut best: (Vec<f64>, f32) = (vec![0.5; n], f32::INFINITY);
    let mut cost = |unit: &[f64], renders: &mut usize, best: &mut (Vec<f64>, f32)| -> f32 {
        *renders += 1;
        let d = distance(&target.render(&to_units(unit)), reference, rate);
        if d < best.1 {
            *best = (unit.to_vec(), d);
        }
        d
    };
    if n == 0 {
        return Fit {
            knobs: Vec::new(),
            distance: distance(&target.render(&[]), reference, rate),
            renders: 1,
        };
    }
    let start: Vec<f64> = match start {
        Some(guess) => guess
            .iter()
            .zip(&bounds)
            .map(|(g, (lo, hi))| f64::from((g - lo) / (hi - lo).max(1e-12)).clamp(0.0, 1.0))
            .collect(),
        None => vec![0.5; n],
    };

    // ---- The separable CMA-ES, in the unit cube ---------------------------
    let mut rng = SplitMix64(seed);
    let lambda = 4 + (3.0 * (n as f64).ln()).floor() as usize;
    let mu = lambda / 2;
    let raw: Vec<f64> = (0..mu)
        .map(|i| ((mu as f64) + 0.5).ln() - ((i + 1) as f64).ln())
        .collect();
    let total: f64 = raw.iter().sum();
    let weights: Vec<f64> = raw.iter().map(|w| w / total).collect();
    let mueff = 1.0 / weights.iter().map(|w| w * w).sum::<f64>();
    let nf = n as f64;
    let cs = (mueff + 2.0) / (nf + mueff + 5.0);
    let ds = 1.0 + 2.0 * ((mueff - 1.0) / (nf + 1.0)).sqrt().max(1.0) - 2.0 + cs;
    let cc = (4.0 + mueff / nf) / (nf + 4.0 + 2.0 * mueff / nf);
    let sep = (nf + 2.0) / 3.0;
    let c1 = (2.0 / ((nf + 1.3).powi(2) + mueff) * sep).min(0.9);
    let cmu =
        ((2.0 * (mueff - 2.0 + 1.0 / mueff) / ((nf + 2.0).powi(2) + mueff)) * sep).min(1.0 - c1);
    let chi = nf.sqrt() * (1.0 - 1.0 / (4.0 * nf) + 1.0 / (21.0 * nf * nf));

    let mut mean = start.clone();
    let mut sigma = 0.3f64;
    let mut c = vec![1.0f64; n];
    let mut ps = vec![0.0f64; n];
    let mut pc = vec![0.0f64; n];
    let cma_budget = budget * 4 / 5;
    let mut generation = 0u32;
    cost(&mean, &mut renders, &mut best);
    while renders + lambda <= cma_budget.max(lambda) && sigma > 1e-4 {
        generation += 1;
        let mut population: Vec<(f32, Vec<f64>, Vec<f64>)> = (0..lambda)
            .map(|_| {
                let y: Vec<f64> = (0..n).map(|j| c[j].sqrt() * rng.normal()).collect();
                let x: Vec<f64> = (0..n)
                    .map(|j| (mean[j] + sigma * y[j]).clamp(0.0, 1.0))
                    .collect();
                // ⚠ The step actually taken, after the box: adapting to a step
                // the clamp refused would steer the search out of bounds.
                let taken: Vec<f64> = (0..n).map(|j| (x[j] - mean[j]) / sigma).collect();
                let f = cost(&x, &mut renders, &mut best);
                (f, x, taken)
            })
            .collect();
        population.sort_by(|a, b| a.0.total_cmp(&b.0));
        let old = mean.clone();
        for j in 0..n {
            mean[j] = (0..mu).map(|i| weights[i] * population[i].1[j]).sum();
        }
        let yw: Vec<f64> = (0..n).map(|j| (mean[j] - old[j]) / sigma).collect();
        for j in 0..n {
            ps[j] = (1.0 - cs) * ps[j] + (cs * (2.0 - cs) * mueff).sqrt() * yw[j] / c[j].sqrt();
        }
        let ps_norm = ps.iter().map(|v| v * v).sum::<f64>().sqrt();
        let hs = ps_norm / (1.0 - (1.0 - cs).powi(2 * generation as i32)).sqrt()
            < (1.4 + 2.0 / (nf + 1.0)) * chi;
        let hs = if hs { 1.0 } else { 0.0 };
        for j in 0..n {
            pc[j] = (1.0 - cc) * pc[j] + hs * (cc * (2.0 - cc) * mueff).sqrt() * yw[j];
            let rank_mu: f64 = (0..mu)
                .map(|i| weights[i] * population[i].2[j] * population[i].2[j])
                .sum();
            c[j] = ((1.0 - c1 - cmu) * c[j]
                + c1 * (pc[j] * pc[j] + (1.0 - hs) * cc * (2.0 - cc) * c[j])
                + cmu * rank_mu)
                .clamp(1e-8, 1e4);
        }
        sigma = (sigma * ((cs / ds) * (ps_norm / chi - 1.0)).exp()).clamp(1e-6, 1.0);
    }

    // ---- Nelder–Mead from the best point, with what is left -----------------
    let mut simplex: Vec<(Vec<f64>, f32)> = Vec::with_capacity(n + 1);
    let origin = best.0.clone();
    simplex.push((origin.clone(), best.1));
    for j in 0..n {
        let mut p = origin.clone();
        p[j] = if p[j] + 0.05 <= 1.0 {
            p[j] + 0.05
        } else {
            p[j] - 0.05
        };
        let f = cost(&p, &mut renders, &mut best);
        simplex.push((p, f));
    }
    while renders < budget {
        simplex.sort_by(|a, b| a.1.total_cmp(&b.1));
        let worst = simplex[n].clone();
        let centroid: Vec<f64> = (0..n)
            .map(|j| simplex[..n].iter().map(|p| p.0[j]).sum::<f64>() / nf)
            .collect();
        let along = |t: f64| -> Vec<f64> {
            (0..n)
                .map(|j| (centroid[j] + t * (centroid[j] - worst.0[j])).clamp(0.0, 1.0))
                .collect()
        };
        let reflected = along(1.0);
        let fr = cost(&reflected, &mut renders, &mut best);
        if fr < simplex[0].1 {
            let expanded = along(2.0);
            let fe = cost(&expanded, &mut renders, &mut best);
            simplex[n] = if fe < fr {
                (expanded, fe)
            } else {
                (reflected, fr)
            };
        } else if fr < simplex[n - 1].1 {
            simplex[n] = (reflected, fr);
        } else {
            let contracted = along(-0.5);
            let fc = cost(&contracted, &mut renders, &mut best);
            if fc < worst.1 {
                simplex[n] = (contracted, fc);
            } else {
                // Shrink towards the best.
                let head = simplex[0].0.clone();
                for point in simplex.iter_mut().skip(1) {
                    let p: Vec<f64> = (0..n)
                        .map(|j| head[j] + 0.5 * (point.0[j] - head[j]))
                        .collect();
                    let f = cost(&p, &mut renders, &mut best);
                    *point = (p, f);
                }
            }
        }
        let spread = simplex.iter().map(|p| p.1).fold(f32::MIN, f32::max)
            - simplex.iter().map(|p| p.1).fold(f32::MAX, f32::min);
        if spread.abs() < 1e-6 {
            break;
        }
    }

    Fit {
        knobs: to_units(&best.0),
        distance: best.1,
        renders,
    }
}

/// How far a sound is from a reference: the multi-resolution log-spectral
/// distance (frames of 256, 1024 and 4096 samples) plus the distance between
/// their loudness envelopes. Zero is the same sound; level is part of it.
///
/// ⚠ Both are compared over the reference's length, the shorter padded with
/// silence, so a sound that rings past the reference is charged for it.
#[must_use]
pub fn distance(sound: &[f32], reference: &[f32], rate: f32) -> f32 {
    let len = reference.len().max(1);
    let a: Vec<f32> = (0..len)
        .map(|i| sound.get(i).copied().unwrap_or(0.0))
        .collect();
    let b = reference;
    let mut spectral = 0.0f32;
    let mut counted = 0;
    for size in [256usize, 1024, 4096] {
        if size > len.next_power_of_two() {
            continue;
        }
        spectral += log_spectral(&a, b, size);
        counted += 1;
    }
    if counted > 0 {
        spectral /= counted as f32;
    }
    let frame = ((0.01 * rate) as usize).max(1);
    let env = |x: &[f32]| -> Vec<f32> {
        x.chunks(frame)
            .map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt())
            .collect()
    };
    let (ea, eb) = (env(&a), env(b));
    let peak = eb.iter().copied().fold(0.0f32, f32::max).max(1e-9);
    let envelope = ea.iter().zip(&eb).map(|(x, y)| (x - y).abs()).sum::<f32>()
        / (peak * eb.len().max(1) as f32);
    spectral + 4.0 * envelope
}

/// Mean absolute difference of log magnitudes, frame by frame, at one size.
fn log_spectral(a: &[f32], b: &[f32], size: usize) -> f32 {
    let hop = size / 2;
    let window: Vec<f32> = (0..size)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / size as f32).cos())
        .collect();
    let spectrum = |x: &[f32], at: usize| -> Vec<f32> {
        let mut re: Vec<f32> = (0..size)
            .map(|i| x.get(at + i).copied().unwrap_or(0.0) * window[i])
            .collect();
        let mut im = vec![0.0f32; size];
        fft(&mut re, &mut im);
        (0..=size / 2)
            .map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt())
            .collect()
    };
    let (mut sum, mut frames) = (0.0f32, 0);
    let mut at = 0;
    while at < b.len() {
        let (sa, sb) = (spectrum(a, at), spectrum(b, at));
        let floor = sb.iter().copied().fold(0.0f32, f32::max) * 1e-4 + 1e-7;
        sum += sa
            .iter()
            .zip(&sb)
            .map(|(x, y)| ((x + floor) / (y + floor)).ln().abs())
            .sum::<f32>()
            / sa.len() as f32;
        frames += 1;
        at += hop;
    }
    sum / frames.max(1) as f32
}

/// In-place radix-2 FFT; `re.len()` must be a power of two.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -std::f32::consts::TAU / len as f32;
        let (wr, wi) = (angle.cos(), angle.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
}

/// SplitMix64 (Steele, Lea & Flood, 2014), with Box–Muller for normals.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn uniform(&mut self) -> f64 {
        ((self.next() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    fn normal(&mut self) -> f64 {
        let (u, v) = (self.uniform(), self.uniform());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 8_000.0;

    /// A decaying sine: knobs are its frequency and its decay time.
    struct Ping;

    impl Target for Ping {
        fn bounds(&self) -> Vec<(f32, f32)> {
            vec![(100.0, 1_000.0), (0.02, 0.5)]
        }
        fn render(&mut self, knobs: &[f32]) -> Vec<f32> {
            (0..2_000)
                .map(|i| {
                    let t = i as f32 / RATE;
                    (std::f32::consts::TAU * knobs[0] * t).sin() * (-t / knobs[1]).exp()
                })
                .collect()
        }
    }

    #[test]
    fn a_sound_is_nearest_itself() {
        let a = Ping.render(&[440.0, 0.1]);
        let b = Ping.render(&[660.0, 0.1]);
        assert!(distance(&a, &a, RATE) < 1e-6);
        assert!(distance(&b, &a, RATE) > 0.5);
    }

    /// ⛔ The round trip TASK-242 asks for, in miniature: knobs rendered, then
    /// fitted back from the render alone.
    #[test]
    fn known_knobs_are_fitted_back() {
        let reference = Ping.render(&[523.0, 0.12]);
        let fitted = fit(&mut Ping, &reference, RATE, 7, 400, None);
        assert!((fitted.knobs[0] - 523.0).abs() < 8.0, "{:?}", fitted.knobs);
        assert!((fitted.knobs[1] - 0.12).abs() < 0.02, "{:?}", fitted.knobs);
        assert!(fitted.renders <= 400);
    }

    /// ⚠ What [`fit`]'s budget promises, held: never more than one past the
    /// knob count over it, at any budget — none at all included.
    #[test]
    fn a_fit_runs_past_its_budget_by_at_most_a_knob_each_and_one() {
        let reference = Ping.render(&[440.0, 0.1]);
        let knobs = Ping.bounds().len();
        for budget in [0, 1, 3, 16, 40, 200] {
            let fitted = fit(&mut Ping, &reference, RATE, 3, budget, None);
            assert!(
                fitted.renders <= budget + knobs + 1,
                "{} renders on a budget of {budget}",
                fitted.renders
            );
        }
    }

    #[test]
    fn the_same_reference_and_seed_give_the_same_knobs() {
        let reference = Ping.render(&[300.0, 0.3]);
        let a = fit(&mut Ping, &reference, RATE, 42, 200, None);
        let b = fit(&mut Ping, &reference, RATE, 42, 200, None);
        assert_eq!(a, b);
    }
}
