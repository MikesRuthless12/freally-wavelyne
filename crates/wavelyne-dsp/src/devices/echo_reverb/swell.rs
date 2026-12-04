//! ⛔⛔ **Swell: the inverted decay** — TASK-651, the long-reverb reference's left half of its
//! decay control: a tail that grows toward its end and stops, like a reverb played backwards.
//!
//! ▶ A real reverse needs the future. What is built is the classic real-time answer: the
//! network's output, shortened, is read back through sixteen taps spread over the swell's
//! length, each louder than the one before, and nothing after the last — so a hit blooms for
//! the length of the decay and is cut off at its top. ⚠ The taps sit a little off an even grid
//! (`OFF_GRID`), so a held note is not combed at the taps' spacing; their gains rise as the
//! square of their place and are scaled so the swell carries the energy the tail did.

use crate::delay::DelayLine;
use crate::device::CHANNELS;

/// How many taps.
const TAPS: usize = 16;

/// The longest swell, in seconds — the line is reserved for it.
pub(super) const LONGEST_S: f64 = 2.0;

/// ⛔ Each tap's place off the even grid, as a share of the spacing — fixed, so a swell
/// renders the same every time.
const OFF_GRID: [f64; TAPS] = [
    0.13, -0.21, 0.08, 0.29, -0.17, 0.02, -0.31, 0.19, -0.05, 0.24, -0.12, 0.33, -0.26, 0.11,
    -0.03, 0.0,
];

/// ⛔ The swell's line and its taps.
#[derive(Clone, Debug)]
pub(super) struct Swell {
    /// The network's output, a line a side.
    lines: Vec<DelayLine>,
    /// Each tap's delay, in whole samples.
    taps: [usize; TAPS],
    /// Each tap's gain.
    gains: [f64; TAPS],
    /// The length the taps were laid for, in samples.
    laid_for: f64,
    /// The longest the line holds, in samples.
    most: f64,
}

impl Swell {
    /// ⛔ Sized for `sample_rate`. Allocates: off the audio thread.
    pub(super) fn new(sample_rate: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (LONGEST_S * sample_rate).ceil() as usize + 8;
        let lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        // ⚠ The gains never change: only where the taps sit does.
        let mut gains: [f64; TAPS] = core::array::from_fn(|at| {
            #[allow(clippy::cast_precision_loss)]
            let place = (at + 1) as f64;
            place * place
        });
        let energy: f64 = gains.iter().map(|gain| gain * gain).sum();
        for gain in &mut gains {
            *gain /= energy.sqrt();
        }
        #[allow(clippy::cast_precision_loss)]
        let most = (LONGEST_S * sample_rate).floor().min(reserve as f64 - 8.0);
        let mut swell = Self {
            lines,
            taps: [0; TAPS],
            gains,
            laid_for: f64::NAN,
            most,
        };
        swell.lay(sample_rate * 0.5);
        swell
    }

    /// Empty the lines.
    pub(super) fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
    }

    /// ⛔ **Lay the taps over `length` samples** — the swell's length. ⚠ Laid again only when
    /// it moved a hundredth of itself, so a gliding decay does not re-lay every block.
    pub(super) fn lay(&mut self, length: f64) {
        let length = length.clamp(64.0, self.most);
        if (length - self.laid_for).abs() <= self.laid_for.abs() * 0.01 {
            return;
        }
        self.laid_for = length;
        #[allow(clippy::cast_precision_loss)]
        let spacing = length / TAPS as f64;
        for (at, tap) in self.taps.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let place = (at as f64 + 0.5 + OFF_GRID[at]).mul_add(spacing, 0.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let whole = place.round().clamp(0.0, self.most) as usize;
            *tap = whole;
        }
    }

    /// ⛔ **One frame in**, and — when `read` — the swell out. ⚠ The line is written whether
    /// or not anyone listens, so turning Swell up never plays something stale.
    pub(super) fn process(&mut self, input: [f64; CHANNELS], read: bool) -> [f64; CHANNELS] {
        let mut out = [0.0; CHANNELS];
        for (channel, line) in self.lines.iter_mut().enumerate() {
            line.write(input[channel]);
            if read {
                out[channel] = self
                    .taps
                    .iter()
                    .zip(&self.gains)
                    .fold(0.0, |sum, (tap, gain)| {
                        line.read_integer(*tap).mul_add(*gain, sum)
                    });
            }
        }
        out
    }
}
