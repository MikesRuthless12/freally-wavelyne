//! ⛔⛔ **Smooth — resonances found against the sound's own envelope, cut only while they ring**
//! (TASK-631; `build-prompts-guide.md` § F-42).
//!
//! ## Per frame, per channel
//!
//! 1. **What it listens to**: the time-smoothed power of each bin (the input, or the key; the
//!    two channels blended by Stereo Link), smoothed a little across neighbouring bins too, so
//!    a frame of noise's own ripple is not taken for a resonance.
//! 2. **The envelope**: over the 0.8 octave around each bin, the straight line that best fits
//!    the level in decibels against octaves, read at the bin — so a sloping spectrum is not a
//!    rise — three times, each pass after the first with every peak clipped to just above the
//!    last, so a resonance does not lift the envelope it is measured against.
//! 3. **The rise**: each bin's level above its envelope — or, in **Firm**, above whichever is
//!    higher of the envelope and a fixed level, so a quiet sound is left alone and a loud one is
//!    cut harder (level-dependent); **Gentle** is level-independent.
//! 4. **Detected** when the rise passes **Prominence** less what the sensitivity curve adds
//!    there, through a soft knee (wide in Gentle, narrow in Firm); then the cut aims at
//!    **Amount** of the whole rise (100 % flattens the peak onto its surroundings, 200 % cuts as
//!    far below as it stood above), no deeper than **Range**.
//! 5. **Spread** by **Precision**: a low Precision averages each cut over up to a sixth of an
//!    octave of its neighbours (wider and shallower), a high one leaves it surgical (narrower and
//!    deeper); **Precision Tilt** leans that between the lows and the highs.
//! 6. **Moved** by Attack (quicker at the top, as an ear expects) and Release, per bin.
//!
//! ## ⛔ Design-around D3 (the patents file: US 10,587,238 B2; EP 4 380 049 A1)
//!
//! The cut is **a real gain multiplied onto each complex STFT bin**, then inverse transform and
//! weighted overlap-add; Delta is the input less the output, latency-aligned. ⛔ Never a
//! minimum-phase impulse response built from the peak outline (no Hilbert transform, no
//! homomorphic or cepstral construction), never a convolution of one with the signal, and the
//! low-latency mode is a **shorter STFT at the full rate**, never subsampled sub-bands each
//! convolved apart (`an_impulse_through_a_held_cut_is_symmetric_not_minimum_phase`).

use crate::filter::flush_denormal;

/// ⛔ **The level Firm measures a rise from at the least**, dB of a full-scale sine's bin.
///
/// ▶ A bin of white noise at −20 dBFS RMS reads about −45 dB through the default frame; this
/// sits 15 dB under that, so ordinary programme is cut as Gentle cuts it and a quiet passage
/// (a tail, a breath, a fade) is left alone.
pub const FIRM_FLOOR_DB: f64 = -60.0;

/// ⛔ Below this a bin is silence and nothing is cut, dB.
const SILENT_DB: f64 = -140.0;

/// ⛔ How far above an envelope a peak may stand before the next pass clips it, dB.
const CLIP_DB: f64 = 1.0;

/// How many passes the envelope takes.
const ENVELOPE_PASSES: usize = 3;

/// ⛔ **Half the envelope's width, octaves** — fixed for a frame, so a resonance is always
/// measured against the same stretch of its surroundings whatever Precision does to the cut.
/// ⚠ Twice as wide for Low Latency, whose 187.5 Hz bins would otherwise leave a resonance a
/// few bins wide most of its own window.
pub const ENVELOPE_HALF_OCTAVES: f64 = 0.4;

/// ⛔ **Half the widest spread Precision gives a cut, octaves** (at 0 %; none at 100 %).
pub const SPREAD_HALF_OCTAVES: f64 = 0.08;

/// What Smooth's controls ask for, worked once a block, per channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Amount as a fraction of the rise (0 … 2), each channel's Stereo Lean applied.
    pub amount: [f64; 2],
    /// Prominence, Focus applied, dB.
    pub prominence_db: f64,
    /// The knee, dB (Gentle wide, Firm narrow).
    pub knee_db: f64,
    /// Firm: the rise measured above [`FIRM_FLOOR_DB`] at the least.
    pub firm: bool,
    /// The deepest cut, dB.
    pub range_db: f64,
    /// ⚠ Detection smoothed over five bins (`true`) or three (`false`, Low Latency's coarse
    /// bins, where five would smear a resonance away).
    pub five_bins: bool,
}

/// ⛔⛔ **Smooth's state and its per-bin tables** — every buffer sized once, for the largest
/// frame, in [`Smooth::with_capacity`].
#[derive(Clone, Debug)]
pub struct Smooth {
    /// The cut each bin wants, dB (0 or more), per channel — held between detections in Eco.
    target: [Vec<f64>; 2],
    /// The cut each bin has, dB (0 or more), per channel.
    cut: [Vec<f64>; 2],
    /// Scratch: the level per bin, dB — clipped by the envelope's passes.
    level: Vec<f64>,
    /// Scratch: the level per bin as it was, dB — what each rise is read from.
    raw: Vec<f64>,
    /// Scratch: the envelope per bin, dB.
    envelope: Vec<f64>,
    /// Scratch: running sums for the box averages (one longer than the bins).
    sums: Vec<f64>,
    /// Scratch: running sums of level × octave, for the envelope's line.
    sums_xy: Vec<f64>,
    /// ⛔ Each bin's place in octaves (`log2` of its index): the envelope's line runs along it.
    octave: Vec<f64>,
    /// Running sums of [`Self::octave`] and of its square (one longer than the bins).
    sums_x: Vec<f64>,
    /// See [`Self::sums_x`].
    sums_xx: Vec<f64>,
    /// ⛔ Each bin's envelope window, `[low, high]` bins, from Precision.
    pub envelope_span: Vec<(usize, usize)>,
    /// ⛔ Each bin's spread window, from Precision.
    pub spread_span: Vec<(usize, usize)>,
    /// ⛔ Each bin's Attack, as the fraction of the way it moves in one hop.
    pub attack: Vec<f64>,
    /// ⛔ Each bin's Release, likewise.
    pub release: Vec<f64>,
}

impl Smooth {
    /// Everything sized for `bins` bins. Off the audio thread.
    #[must_use]
    pub fn with_capacity(bins: usize) -> Self {
        let octave: Vec<f64> = (0..bins)
            .map(|bin| {
                #[allow(clippy::cast_precision_loss)]
                let at = bin.max(1) as f64;
                at.log2()
            })
            .collect();
        let mut sums_x = vec![0.0; bins + 1];
        let mut sums_xx = vec![0.0; bins + 1];
        for (bin, x) in octave.iter().enumerate() {
            sums_x[bin + 1] = sums_x[bin] + x;
            sums_xx[bin + 1] = x.mul_add(*x, sums_xx[bin]);
        }
        Self {
            target: [vec![0.0; bins], vec![0.0; bins]],
            cut: [vec![0.0; bins], vec![0.0; bins]],
            level: vec![0.0; bins],
            raw: vec![0.0; bins],
            envelope: vec![0.0; bins],
            sums: vec![0.0; bins + 1],
            sums_xy: vec![0.0; bins + 1],
            octave,
            sums_x,
            sums_xx,
            envelope_span: vec![(0, 0); bins],
            spread_span: vec![(0, 0); bins],
            attack: vec![1.0; bins],
            release: vec![1.0; bins],
        }
    }

    /// No cut anywhere.
    pub fn reset(&mut self) {
        for channel in 0..2 {
            self.target[channel].fill(0.0);
            self.cut[channel].fill(0.0);
        }
    }

    /// The cut each bin of `channel` has now, dB (0 or more).
    #[must_use]
    pub fn cut(&self, channel: usize) -> &[f64] {
        &self.cut[channel.min(1)]
    }

    /// ⛔⛔ **Detection**: where `channel`'s cuts should be, from `heard` (the time-smoothed,
    /// calibrated power per bin) and `curve` (the sensitivity curve, dB per bin). The audio
    /// thread: nothing allocated.
    pub fn detect(
        &mut self,
        channel: usize,
        heard: &[f64],
        curve: &[f64],
        settings: &Settings,
        bins: usize,
    ) {
        let channel = channel.min(1);
        let bins = bins.min(heard.len()).min(curve.len()).min(self.level.len());
        if bins < 3 {
            return;
        }
        // ⛔ The level, dB, from a power smoothed a little across neighbouring bins.
        for bin in 0..bins {
            let level = crate::level::power_to_db(across(heard, bin, bins, settings.five_bins));
            self.raw[bin] = level;
            self.level[bin] = level;
        }
        // ⛔ The envelope, three times: each pass after the first with every peak clipped just
        // above the one before, so a resonance does not lift the envelope it is measured from.
        for pass in 0..ENVELOPE_PASSES {
            if pass > 0 {
                for bin in 0..bins {
                    self.level[bin] = self.level[bin].min(self.envelope[bin] + CLIP_DB);
                }
            }
            self.fit_envelope(bins);
        }
        // ⚠ The clipped level was only the envelope's input: each rise is read from the level as
        // it was.
        let target = &mut self.target[channel];
        target[0] = 0.0;
        target[bins - 1] = 0.0;
        for bin in 1..bins - 1 {
            let level = self.raw[bin];
            if level <= SILENT_DB || curve[bin] <= super::curve::FLOOR_DB + 0.5 {
                target[bin] = 0.0;
                continue;
            }
            let reference = if settings.firm {
                self.envelope[bin].max(FIRM_FLOOR_DB)
            } else {
                self.envelope[bin]
            };
            let rise = level - reference;
            let over = rise - (settings.prominence_db - curve[bin]);
            let weight = knee(over, settings.knee_db);
            target[bin] =
                (settings.amount[channel] * rise.max(0.0) * weight).min(settings.range_db);
        }
        // ⛔ Spread by Precision — the target averaged over its window (the level buffer, done
        // with, is the scratch).
        self.level[..bins].copy_from_slice(&target[..bins]);
        box_average(&self.level, &self.spread_span, &mut self.sums, target, bins);
    }

    /// ⛔⛔ **The envelope: at each bin, the straight line that best fits the level over its
    /// window, in decibels against octaves, read at the bin.**
    ///
    /// ▶ A plain average reads a sloping spectrum as a rise: pink noise falls three decibels an
    /// octave, so over a window of linearly spaced bins the average sits under the low end and
    /// the lowest bins stood out as resonances (Firm cut 2 dB at 50 Hz). A line follows the
    /// slope and leaves only what stands above it. Running sums: one pass, any window.
    fn fit_envelope(&mut self, bins: usize) {
        let bins = bins
            .min(self.level.len())
            .min(self.envelope_span.len())
            .min(self.sums_x.len().saturating_sub(1));
        self.sums[0] = 0.0;
        self.sums_xy[0] = 0.0;
        for bin in 0..bins {
            let (x, y) = (self.octave[bin], self.level[bin]);
            self.sums[bin + 1] = self.sums[bin] + y;
            self.sums_xy[bin + 1] = x.mul_add(y, self.sums_xy[bin]);
        }
        for bin in 0..bins {
            let (low, high) = self.envelope_span[bin];
            let high = high.min(bins - 1);
            let low = low.min(high);
            #[allow(clippy::cast_precision_loss)]
            let n = (high - low + 1) as f64;
            let range = |sums: &[f64]| (sums[high + 1] - sums[low]) / n;
            let (mean_x, mean_y) = (range(&self.sums_x), range(&self.sums));
            let spread = mean_x.mul_add(-mean_x, range(&self.sums_xx));
            let together = mean_x.mul_add(-mean_y, range(&self.sums_xy));
            let slope = if spread > 1e-9 {
                together / spread
            } else {
                0.0
            };
            self.envelope[bin] = slope.mul_add(self.octave[bin] - mean_x, mean_y);
        }
    }

    /// ⛔ **One hop of movement**: each bin's cut toward its target, by its Attack when it
    /// deepens and its Release when it lets go. Answers the gain per bin into `gains` (linear,
    /// real and never negative — D3).
    pub fn advance(&mut self, channel: usize, bins: usize, gains: &mut [f64]) {
        let channel = channel.min(1);
        let bins = bins.min(gains.len()).min(self.attack.len());
        let (target, cut) = (&self.target[channel], &mut self.cut[channel]);
        for bin in 0..bins {
            let aim = target[bin];
            let now = cut[bin];
            let step = if aim > now {
                self.attack[bin]
            } else {
                self.release[bin]
            };
            let moved = flush_denormal((aim - now).mul_add(step, now));
            cut[bin] = if moved < 1e-9 { 0.0 } else { moved };
            // ⚠ Most bins are cut by nothing, and a gain of exactly one costs no `exp`.
            gains[bin] = if cut[bin] == 0.0 {
                1.0
            } else {
                (-cut[bin] * DB_TO_LN).exp()
            };
        }
    }
}

/// `ln(10) / 20`: a gain in decibels to the exponent of its amplitude.
const DB_TO_LN: f64 = core::f64::consts::LN_10 / 20.0;

/// ⛔ **`heard` at `bin`, smoothed across its neighbours** — weights 1, 2, 3, 2, 1 over five
/// bins (or 1, 2, 1 over three), the edges held, so one frame of noise's own ripple is not taken
/// for a resonance while a resonance a few bins wide keeps nearly all its height.
fn across(heard: &[f64], bin: usize, bins: usize, five: bool) -> f64 {
    let at = |offset: isize| {
        let index = bin.saturating_add_signed(offset).min(bins - 1);
        heard[index]
    };
    if five {
        (at(-2) + 2.0 * at(-1) + 3.0 * at(0) + 2.0 * at(1) + at(2)) / 9.0
    } else {
        (at(-1) + 2.0 * at(0) + at(1)) / 4.0
    }
}

/// ⛔ **A soft knee from 0 (at `over` ≤ 0) to 1 (at `over` ≥ `width`)**, smooth at both ends.
#[must_use]
pub fn knee(over: f64, width: f64) -> f64 {
    if over <= 0.0 {
        return 0.0;
    }
    if width <= 1e-9 || over >= width {
        return 1.0;
    }
    let t = over / width;
    t * t * 2.0f64.mul_add(-t, 3.0)
}

/// ⛔ **The average of `values` over each bin's `[low, high]` window** into `out`, by running
/// sums: one pass, whatever the windows' widths.
fn box_average(
    values: &[f64],
    spans: &[(usize, usize)],
    sums: &mut [f64],
    out: &mut [f64],
    bins: usize,
) {
    let bins = bins
        .min(values.len())
        .min(spans.len())
        .min(out.len())
        .min(sums.len().saturating_sub(1));
    sums[0] = 0.0;
    for bin in 0..bins {
        sums[bin + 1] = sums[bin] + values[bin];
    }
    for bin in 0..bins {
        let (low, high) = spans[bin];
        let high = high.min(bins - 1);
        let low = low.min(high);
        #[allow(clippy::cast_precision_loss)]
        let width = (high - low + 1) as f64;
        out[bin] = (sums[high + 1] - sums[low]) / width;
    }
}
