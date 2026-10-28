//! The per-sound checks (PRD FR-145, and FR-151 per perspective): what every
//! sound of every kit must pass, at every perspective it has. The crate's
//! tests run them over everything; `drumsynth` runs them on every render it
//! hashes (and writes) and fails, listing each problem.
//!
//! For one sound at one perspective — its six renders, `[layer][robin]`:
//!
//! - **Peak:** the loudest layer's peak is between −6 and −0.3 dBFS.
//! - **No DC:** each channel's mean is under 0.001.
//! - **No click at the start:** the first sample is silent (under −80 dBFS)
//!   and the first millisecond never outruns a straight line from silence to
//!   the render's peak in half a millisecond (`|x[n]| ≤ peak · (n + 1) / 24`
//!   for the first 24 samples). A step, or a spike far over the hit, fails.
//! - **A clean tail:** every sample of the last 10 ms is under −60 dBFS.
//! - **The round robins differ:** their difference is at least −40 dB
//!   against the sound (RMS of `a − b` over RMS of `a`), at every layer.
//! - **Louder layers are louder:** the RMS of layer 0 < layer 1 < layer 2,
//!   for each round robin, over the same window (the shortest of the three).
//!
//! And every render is finite, not silent, and one or two channels of equal
//! length.

use crate::{Render, LAYERS, RATE, ROBINS};

/// The loudest layer's peak: −6 to −0.3 dBFS.
pub const PEAK_DB: (f64, f64) = (-6.0, -0.3);
/// The largest mean a channel may have.
pub const DC_MAX: f64 = 0.001;
/// The first sample's ceiling.
pub const ONSET_FIRST_DB: f64 = -80.0;
/// The onset's slope: at most the peak in this many samples (half a millisecond).
pub const ONSET_SAMPLES: usize = (RATE / 2_000) as usize;
/// The tail: the last 10 ms…
pub const TAIL_SAMPLES: usize = (RATE / 100) as usize;
/// …under −60 dBFS.
pub const TAIL_DB: f64 = -60.0;
/// The round robins' smallest difference.
pub const ROBINS_DB: f64 = -40.0;

fn db(x: f64) -> f64 {
    20.0 * libm::log10(x.max(1e-30))
}

/// The largest sample, as a ratio.
pub fn peak(r: &Render) -> f64 {
    r.channels
        .iter()
        .flat_map(|c| c.iter())
        .fold(0.0, |m, x| m.max(f64::from(x.abs())))
}

/// The RMS over the first `frames` frames, every channel together.
pub fn rms(r: &Render, frames: usize) -> f64 {
    let mut sum = 0.0;
    let mut n = 0usize;
    for c in &r.channels {
        for x in c.iter().take(frames) {
            sum += f64::from(*x) * f64::from(*x);
        }
        n += frames.min(c.len());
    }
    libm::sqrt(sum / n.max(1) as f64)
}

/// How far apart two renders are, in dB: RMS of `a − b` (the shorter one
/// padded with silence) over RMS of `a`.
pub fn difference_db(a: &Render, b: &Render) -> f64 {
    let mut diff = 0.0;
    let mut own = 0.0;
    for (ca, cb) in a.channels.iter().zip(&b.channels) {
        for i in 0..ca.len().max(cb.len()) {
            let x = f64::from(ca.get(i).copied().unwrap_or(0.0));
            let y = f64::from(cb.get(i).copied().unwrap_or(0.0));
            diff += (x - y) * (x - y);
            own += x * x;
        }
    }
    10.0 * libm::log10(diff.max(1e-30) / own.max(1e-30))
}

/// One render's own problems (shape, DC, onset, tail).
fn render_problems(label: &str, r: &Render, out: &mut Vec<String>) {
    let frames = r.frames();
    if r.channels.is_empty() || r.channels.len() > 2 || r.channels.iter().any(|c| c.len() != frames)
    {
        out.push(format!("{label}: not one or two channels of equal length"));
        return;
    }
    if r.channels.iter().flatten().any(|x| !x.is_finite()) {
        out.push(format!("{label}: a sample is not finite"));
        return;
    }
    let p = peak(r);
    if p <= 0.0 || frames <= TAIL_SAMPLES {
        out.push(format!("{label}: silent or shorter than its tail"));
        return;
    }
    for (c, ch) in r.channels.iter().enumerate() {
        let mean = ch.iter().map(|x| f64::from(*x)).sum::<f64>() / frames as f64;
        if mean.abs() >= DC_MAX {
            out.push(format!("{label} ch{c}: DC {mean:.5} (at most {DC_MAX})"));
        }
        let first = db(f64::from(ch[0].abs()));
        if first > ONSET_FIRST_DB {
            out.push(format!(
                "{label} ch{c}: starts at {first:.1} dBFS, not silence"
            ));
        }
        for (n, x) in ch.iter().take(ONSET_SAMPLES).enumerate() {
            let limit = p * (n + 1) as f64 / ONSET_SAMPLES as f64;
            if f64::from(x.abs()) > limit {
                out.push(format!(
                    "{label} ch{c}: clicks at its start (sample {n} is {:.1}% of the peak)",
                    100.0 * f64::from(x.abs()) / p
                ));
                break;
            }
        }
        let tail = ch[frames - TAIL_SAMPLES..]
            .iter()
            .fold(0.0f64, |m, x| m.max(f64::from(x.abs())));
        if db(tail) >= TAIL_DB {
            out.push(format!(
                "{label} ch{c}: its last 10 ms reach {:.1} dBFS (under {TAIL_DB})",
                db(tail)
            ));
        }
    }
}

/// Every problem with one sound at one perspective, `renders[layer][robin]`
/// (empty when it passes). `label` names it in each message.
pub fn check(label: &str, renders: &[[Render; ROBINS]; LAYERS]) -> Vec<String> {
    let mut out = Vec::new();
    for (l, layer) in renders.iter().enumerate() {
        for (r, render) in layer.iter().enumerate() {
            render_problems(&format!("{label} v{} rr{}", l + 1, r + 1), render, &mut out);
        }
    }
    if !out.is_empty() {
        return out;
    }
    let loudest = renders[LAYERS - 1].iter().map(peak).fold(0.0, f64::max);
    let (lo, hi) = PEAK_DB;
    if !(lo..=hi).contains(&db(loudest)) {
        out.push(format!(
            "{label}: its loudest peak is {:.2} dBFS (−6 to −0.3)",
            db(loudest)
        ));
    }
    for (l, layer) in renders.iter().enumerate() {
        let d = difference_db(&layer[0], &layer[1]);
        if d < ROBINS_DB {
            out.push(format!(
                "{label} v{}: the round robins differ by only {d:.1} dB (at least {ROBINS_DB})",
                l + 1
            ));
        }
    }
    for r in 0..ROBINS {
        let window = renders.iter().map(|l| l[r].frames()).min().unwrap_or(0);
        let loud: Vec<f64> = renders.iter().map(|l| rms(&l[r], window)).collect();
        if loud.windows(2).any(|w| w[0] >= w[1]) {
            let shown: Vec<String> = loud.iter().map(|x| format!("{:.1}", db(*x))).collect();
            out.push(format!(
                "{label} rr{}: the layers do not grow louder (RMS {} dBFS)",
                r + 1,
                shown.join(" / ")
            ));
        }
    }
    out
}
