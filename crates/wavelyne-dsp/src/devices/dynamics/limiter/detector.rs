//! ⛔ **`Wavelyne Limiter`'s true-peak detector** — the studio's BS.1770 interpolator
//! (`wavelyne_studio::loudness::TruePeak`) at each factor, built once, with an exact skip.
//!
//! ▶ At 32× the interpolator is 31 dot products of twelve taps a sample, and the multiband mode
//! runs ten of them. Most of the time most of them cannot matter: a gain is needed only where
//! the reading passes the threshold, and no reading can pass the loudest of the twelve samples
//! it is made of times the kernel's largest absolute tap sum ([`KERNEL_GAIN`]). So while the last
//! twelve samples are all that far under the threshold, the answer is known — no gain — and the
//! interpolator is left idle. ⛔ **Exact, not approximate**: the needed gain is one whether the
//! reading or the bound is handed over, and when the signal comes back the interpolator is
//! rebuilt from the last twelve samples, which is all its state is — so every reading after is
//! the one it would have made, bit for bit (`the_skip_changes_nothing`).

use wavelyne_studio::loudness::TruePeak;

/// The factors the detector reads at, in the selector's order.
pub(super) const FACTORS: [usize; 6] = [1, 2, 4, 8, 16, 32];

/// The samples one reading is made of.
const WINDOW: usize = TruePeak::SPAN + 1;

/// ⛔ Over every phase's `Σ|tap|` of the interpolator (a Hann-windowed sinc of twelve taps: 1.86
/// at the half sample, less elsewhere, one at the sample): no reading passes the window's
/// loudest sample times this. `the_bound_holds_against_the_worst_pattern` holds it.
pub(super) const KERNEL_GAIN: f64 = 2.0;

/// ⚠ How many samples in a row must be provably quiet before the interpolator is let idle — so a
/// signal hovering at the edge does not rebuild it every few samples.
const QUIET_BEFORE_IDLE: usize = 64;

/// One channel's (or one band's) detector.
#[derive(Clone, Debug)]
pub(super) struct Detector {
    /// The interpolator at each factor, all built here so the selector never allocates.
    peaks: [TruePeak; FACTORS.len()],
    /// The last [`WINDOW`] samples, a ring; the next to be written (the oldest) at `at`.
    recent: [f32; WINDOW],
    at: usize,
    /// Provably quiet samples in a row.
    quiet: usize,
    /// Whether the active interpolator is idle (its history stale).
    idle: bool,
}

impl Detector {
    /// Every interpolator designed, from silence. ⚠ Allocates: off the audio thread.
    pub(super) fn new() -> Self {
        Self {
            peaks: FACTORS.map(TruePeak::with_factor),
            recent: [0.0; WINDOW],
            at: 0,
            quiet: 0,
            idle: false,
        }
    }

    /// Back to silence.
    pub(super) fn reset(&mut self) {
        for peak in &mut self.peaks {
            peak.reset();
        }
        self.recent = [0.0; WINDOW];
        self.at = 0;
        self.quiet = 0;
        self.idle = false;
    }

    /// ⛔ The interpolator at `choice` rebuilt from the last samples (oldest first), less the
    /// newest `skip_newest`: it then reads exactly as if it had run all along.
    fn rebuild(&mut self, choice: usize, skip_newest: usize) {
        let peak = &mut self.peaks[choice];
        peak.reset();
        for back in (skip_newest + 1..=WINDOW).rev() {
            let _ = peak.push(self.recent[(self.at + WINDOW - back) % WINDOW]);
        }
    }

    /// ⚠ The factor moved: the new one's interpolator brought up to date (a reset would read a
    /// silence that was never there).
    pub(super) fn switch_to(&mut self, choice: usize) {
        if !self.idle {
            self.rebuild(choice, 0);
        }
    }

    /// ⛔ **`x` in; the true peak out** — or, while the last twelve samples provably cannot pass
    /// `threshold`, a bound under it (which asks for no gain, as the reading would).
    pub(super) fn push(&mut self, x: f32, choice: usize, threshold: f64) -> f64 {
        self.recent[self.at] = x;
        self.at = (self.at + 1) % WINDOW;
        let loudest = self
            .recent
            .iter()
            .fold(0.0_f32, |most, sample| most.max(sample.abs()));
        let bound = f64::from(loudest) * KERNEL_GAIN;
        if bound <= threshold {
            self.quiet = self.quiet.saturating_add(1);
            if self.quiet >= QUIET_BEFORE_IDLE {
                self.idle = true;
            }
            if self.idle {
                return bound;
            }
        } else {
            self.quiet = 0;
        }
        if self.idle {
            // ⚠ Back from idle: the eleven before this one, then this one.
            self.rebuild(choice, 1);
            self.idle = false;
        }
        f64::from(self.peaks[choice].push(x))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f64::consts::PI;

    #[test]
    fn the_bound_holds_against_the_worst_pattern() {
        // ⛔ The worst a reading can be against its window's loudest sample: every sample at
        // full scale with the sign of the tap it meets, at every phase of every factor. Each
        // must stay under the bound the skip trusts.
        for factor in FACTORS {
            for phase in 1..factor {
                #[allow(clippy::cast_precision_loss)]
                let frac = phase as f64 / factor as f64;
                let mut peak = TruePeak::with_factor(factor);
                let mut reading = 0.0_f64;
                // The interpolator's own kernel, for the signs only (as `TruePeak` designs it).
                #[allow(clippy::cast_precision_loss)]
                let half = WINDOW as f64 / 2.0;
                let signs: Vec<f32> = (0..WINDOW)
                    .map(|k| {
                        #[allow(clippy::cast_precision_loss)]
                        let t = k as f64 - half + 1.0 - frac;
                        let sinc = if t.abs() < 1e-12 {
                            1.0
                        } else {
                            (PI * t).sin() / (PI * t)
                        };
                        let window = 0.5 + 0.5 * (PI * t / half).cos();
                        if sinc * window.max(0.0) >= 0.0 {
                            1.0
                        } else {
                            -1.0
                        }
                    })
                    .collect();
                for sample in &signs {
                    reading = reading.max(f64::from(peak.push(*sample)));
                }
                assert!(
                    reading < KERNEL_GAIN,
                    "{factor}x, phase {phase}: a reading of {reading} passed the bound"
                );
            }
        }
    }

    #[test]
    fn the_skip_changes_nothing() {
        // ⛔ Against the interpolator run all along: loud, then quiet for long enough to idle,
        // then loud again, at every factor — every reading over the threshold the same to the
        // bit, and every skipped one under it.
        let threshold = 0.5;
        for (choice, factor) in FACTORS.iter().enumerate() {
            let mut skipping = Detector::new();
            let mut plain = TruePeak::with_factor(*factor);
            let mut skipped = 0_usize;
            for n in 0..4_000 {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64;
                let level: f64 = if (1_000..2_500).contains(&n) {
                    0.05
                } else {
                    0.9
                };
                #[allow(clippy::cast_possible_truncation)]
                let x = level.mul_add((t * 0.37).sin(), 0.1 * level * (t * 2.9).sin()) as f32;
                let reading = skipping.push(x, choice, threshold);
                let truth = f64::from(plain.push(x));
                if truth > threshold || reading > threshold {
                    assert_eq!(reading.to_bits(), truth.to_bits(), "{factor}x at {n}");
                } else {
                    assert!(reading <= threshold && truth <= threshold);
                    if reading.to_bits() != truth.to_bits() {
                        skipped += 1;
                    }
                }
            }
            // ⚠ The presence half: the quiet stretch was skipped.
            assert!(skipped > 1_000, "{factor}x skipped only {skipped}");
        }
    }

    #[test]
    fn a_factor_switch_reads_as_if_it_had_run_all_along() {
        let mut switching = Detector::new();
        let mut eight = TruePeak::with_factor(8);
        for n in 0..500 {
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let x = (0.9 * (n as f64 * 1.3).sin()) as f32;
            let choice = if n < 250 { 2 } else { 3 };
            if n == 250 {
                switching.switch_to(3);
            }
            let reading = switching.push(x, choice, 0.0);
            let truth = f64::from(eight.push(x));
            if n >= 250 {
                assert_eq!(reading.to_bits(), truth.to_bits(), "at {n}");
            }
        }
    }
}
