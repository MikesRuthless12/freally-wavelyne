//! Onsets (FR-158): where something begins — a struck key, a plucked string, a clap, a sung
//! syllable's attack. Found in the spectrum, placed in the waveform:
//!
//! 1. **Spectral flux** each hop: the log-compressed magnitudes' rise since the frame before
//!    (half-wave rectified; the frame before max-filtered across neighbouring bins, so a
//!    vibrato's sliding partials don't count as new ones), averaged over the bins.
//! 2. **An adaptive threshold** — the recent flux's median, scaled, plus a floor — and **peak
//!    picking**: a local maximum over it and over what the last onset's flux leaves (falling
//!    with [`FLUX_MEMORY_MS`]: a room answering a short stroke is no stroke), at least
//!    [`ONSET_GAP_MS`] after the last.
//! 3. **Placed to the sample:** the flux peak only says which 43 ms frame the attack is in.
//!    Around the flux's estimate the onset is the waveform's change point: the sample where
//!    the 10 ms after it hold the most energy against the 30 ms before it (longer than the
//!    lowest note's period, so a low note's own ripple is no attack). On a clean attack it
//!    lands within a fraction of a millisecond. (A 1 ms RMS crossing half the attack's peak
//!    lands up to a period late on a low note whose first cycle is weaker than its later
//!    crests, so it only measures the level.) Without a rise of at least [`ATTACK_RATIO`] — a
//!    note under a louder one still ringing, a legato change — it keeps the flux's estimate
//!    (within about 10 ms), and such an onset needs 80 ms since the last.
//!
//! 4. **A swell** (a kit's brush swept across the snare; [`Onsets::set_swells`]) rises out of
//!    the room's floor with no attack, too slowly for the flux to see it begin: the band over
//!    [`SWELL_HZ`] climbing steadily from [`SWELL_FROM_DB`] to [`SWELL_DB`] over its floor, over
//!    at least [`SWELL_MS`], is one. Its start is where that climb, followed back (a line through
//!    its levels hop by hop), leaves the level it rose from; and while it goes on, it is the one
//!    onset (a tap on a sweep still rising is heard with it).
//!
//! The decision waits a few hops past the peak (for the attack to finish rising), so an onset
//! is handed on at most [`Onsets::lag`] samples after it began.

use super::frames::{db, samples, Biquad, Frames};
use super::{
    ATTACK_RATIO, FLUX_FACTOR, FLUX_GAMMA, FLUX_MEDIAN_FRAMES, FLUX_MEMORY_MS, FLUX_OFFSET,
    ONSET_GAP_MS, ONSET_MIN_DB, SWELL_DB, SWELL_DIP_DB, SWELL_FROM_DB, SWELL_HZ, SWELL_MS,
    SWELL_QUIET_MS,
};

/// An onset: the sample it began on, and its attack's level (dBFS, a sine at full scale 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Onset {
    pub at: u64,
    pub level_db: i8,
}

/// How many recent flux values the threshold's median reads (fixed, so nothing allocates).
const HISTORY: usize = 32;

/// How many hops a swell's band levels are kept (≈ 340 ms at 48 kHz).
const SWELL_HOPS: usize = 64;

/// The band over [`SWELL_HZ`], hop by hop: where a swell is under way and where it began.
struct Swell {
    high: Biquad,
    buf: Vec<f32>,
    /// Each hop's level (dB), the latest at `count − 1` (mod [`SWELL_HOPS`]).
    level: [f32; SWELL_HOPS],
    count: usize,
    /// The least hops a swell's climb from [`SWELL_FROM_DB`] to [`SWELL_DB`] takes, and the
    /// least it rises out of at its floor ([`SWELL_QUIET_MS`]).
    slow: usize,
    quiet: usize,
}

impl Swell {
    fn new(rate: f32, hop: usize) -> Self {
        let hop_ms = hop as f32 * 1_000.0 / rate;
        Self {
            high: Biquad::high(rate, f64::from(SWELL_HZ), std::f64::consts::FRAC_1_SQRT_2),
            buf: vec![0.0; hop],
            level: [0.0; SWELL_HOPS],
            count: 0,
            slow: (SWELL_MS / hop_ms).ceil() as usize,
            quiet: (SWELL_QUIET_MS / hop_ms).ceil() as usize,
        }
    }

    /// The hop just ended's level.
    fn hop(&mut self, frames: &Frames) {
        let hop = self.buf.len();
        frames.copy(frames.end().wrapping_sub(hop as u64), &mut self.buf);
        let mut sum = 0.0f64;
        for &x in &self.buf {
            let y = self.high.step(f64::from(x));
            sum += y * y;
        }
        self.level[self.count % SWELL_HOPS] = db(sum / hop as f64);
        self.count += 1;
    }

    /// The swell the latest hop (ending at `now`, `hop` samples long) is in, if it is in one:
    /// the sample it began on.
    fn start(&self, now: u64, hop: usize) -> Option<u64> {
        let kept = self.count.min(SWELL_HOPS);
        if kept < self.quiet + self.slow + 2 {
            return None;
        }
        // Hop `k` back from the latest.
        let level = |k: usize| self.level[(self.count - 1 - k) % SWELL_HOPS];
        let floor = (0..kept).map(level).fold(f32::MAX, f32::min);
        if level(0) < floor + SWELL_DB {
            return None;
        }
        // The climb: back to the last hop under `SWELL_FROM_DB` over the floor (one is: the
        // floor's own), never falling far under its loudest yet.
        let first = (0..kept).find(|&k| level(k) <= floor + SWELL_FROM_DB)? - 1;
        // Out of the floor: the room quiet before it, not a stroke's room answering it.
        if first + self.quiet >= kept
            || (first + 1..=first + self.quiet).any(|k| level(k) > floor + SWELL_FROM_DB)
        {
            return None;
        }
        let mut loudest = f32::MIN;
        for k in (0..=first).rev() {
            loudest = loudest.max(level(k));
            if level(k) < loudest - SWELL_DIP_DB {
                return None;
            }
        }
        // Slow: from `SWELL_FROM_DB` to `SWELL_DB` over the floor in no less than `slow`.
        let top = (0..=first).rev().find(|&k| level(k) >= floor + SWELL_DB)?;
        if first - top < self.slow {
            return None;
        }
        // What it rose from: the hops before the climb, on average.
        let from = (first + 1..kept).map(level).sum::<f32>() / (kept - first - 1) as f32;
        // A line through the climb's levels (hops back, so its slope is negative), followed
        // back to that level — no further than the climb's own length again.
        let m = (first - top + 1) as f32;
        let (mx, my) = (top..=first).fold((0.0, 0.0), |(x, y), k| (x + k as f32, y + level(k)));
        let (mx, my) = (mx / m, my / m);
        let (mut sxy, mut sxx) = (0.0f32, 0.0f32);
        for k in top..=first {
            sxy += (k as f32 - mx) * (level(k) - my);
            sxx += (k as f32 - mx).powi(2);
        }
        let slope = sxy / sxx;
        if slope >= 0.0 {
            return None;
        }
        let back = (mx + (from - my) / slope).clamp(first as f32, (2 * first - top) as f32);
        // Hop `k` back is centred `(k + ½)` hops before `now`.
        Some(now.saturating_sub(((back + 0.5) * hop as f32).round() as u64))
    }

    fn reset(&mut self) {
        self.high.reset();
        self.count = 0;
    }
}

/// A flux peak waiting for the attack to finish rising.
#[derive(Clone, Copy, Debug)]
struct Candidate {
    /// The end of the frame the flux peaked in.
    end: u64,
    strength: f32,
}

/// The onset detector at one rate.
pub struct Onsets {
    lo_bin: usize,
    hi_bin: usize,
    prev: Vec<f32>,
    cur: Vec<f32>,
    flux: [f32; HISTORY],
    frames_seen: usize,
    pending: Option<Candidate>,
    /// The last onset's flux, falling by `fade` a hop: a peak under it is no onset.
    memory: f32,
    fade: f32,
    /// The swells' watch, when it listens for them ([`Onsets::set_swells`]).
    swell: Swell,
    swells: bool,
    /// The threshold's factor on the recent median ([`FLUX_FACTOR`], or a kind's own).
    factor: f32,
    last_at: Option<u64>,
    /// The least gap between onsets (and between an onset and one the waveform doesn't show),
    /// the lookahead past a flux peak, the flux's estimate of the onset before a peak frame's
    /// end, how far either side of it the waveform is searched, the change point's windows
    /// before and after, and the level's RMS (all samples).
    gap: u64,
    quiet_gap: u64,
    lookahead: u64,
    coarse: u64,
    reach: u64,
    before: usize,
    after: usize,
    rms: usize,
    seg: Vec<f32>,
    energy: Vec<f64>,
}

impl Onsets {
    /// A detector at `rate` over frames of `frame` samples every `hop`. Allocates.
    pub fn new(rate: f32, frame: usize, hop: usize) -> Self {
        let ms = |m: f32| samples(m, rate) as u64;
        let bin_hz = rate / frame as f32;
        let lo_bin = ((30.0 / bin_hz).ceil() as usize).max(1);
        let hi_bin = ((16_000.0f32.min(rate * 0.45) / bin_hz) as usize).min(frame / 2);
        let lookahead = ms(20.0).div_ceil(hop as u64) * hop as u64;
        // The flux peaks with the attack a quarter to a half of a frame before the frame's end.
        let coarse = frame as u64 * 3 / 8;
        let reach = frame as u64 * 3 / 8;
        let before = ms(30.0) as usize;
        let after = ms(10.0) as usize;
        let rms = ms(1.0).max(1) as usize;
        let window = (coarse + reach + lookahead) as usize + hop + before + 2 * after + rms;
        Self {
            lo_bin,
            hi_bin,
            prev: vec![0.0; frame / 2 + 1],
            cur: vec![0.0; frame / 2 + 1],
            flux: [0.0; HISTORY],
            frames_seen: 0,
            memory: 0.0,
            swell: Swell::new(rate, hop),
            swells: false,
            fade: (-(hop as f32) / (FLUX_MEMORY_MS * rate / 1_000.0)).exp(),
            pending: None,
            factor: FLUX_FACTOR,
            last_at: None,
            gap: ms(ONSET_GAP_MS),
            quiet_gap: ms(80.0),
            lookahead,
            coarse,
            reach,
            before,
            after,
            rms,
            seg: vec![0.0; window],
            energy: vec![0.0; window + 1],
        }
    }

    /// The most samples between an onset's start and its being handed on.
    pub fn lag(&self) -> u64 {
        self.seg.len() as u64
    }

    /// How many past samples it reads.
    pub fn history(&self) -> usize {
        self.seg.len()
    }

    /// One hop: `frames` has just analysed its latest frame. Each onset it is now sure of goes
    /// to `out`.
    pub fn frame(&mut self, frames: &Frames, out: &mut impl FnMut(Onset)) {
        let flux = self.flux_of(frames.magnitudes());
        let t = self.frames_seen;
        self.flux[t % HISTORY] = flux;
        self.frames_seen += 1;
        let end = frames.end();
        if let Some(c) = self.pending {
            if end >= c.end + self.lookahead {
                self.pending = None;
                if let Some(onset) = self.place(frames, c) {
                    self.last_at = Some(onset.at);
                    out(onset);
                }
            }
        }
        self.memory *= self.fade;
        // A swell with no flux peak of its own: a candidate where it is now.
        if self.swells {
            self.swell.hop(frames);
            if self.pending.is_none() {
                let start = self.swell.start(end, frames.hop());
                if start.is_some_and(|s| self.last_at.is_none_or(|last| s >= last + self.gap)) {
                    self.pending = Some(Candidate { end, strength: 0.0 });
                }
            }
        }
        // The frame before this one, if it is a peak over the threshold and over what the last
        // onset's flux leaves (the room answering a short stroke). Before the first frame there
        // was silence: no flux.
        if t < 1 {
            return;
        }
        let at = |back: usize| t.checked_sub(back).map_or(0.0, |i| self.flux[i % HISTORY]);
        let peak = at(1);
        let local = peak > at(0) && peak >= at(2) && peak >= at(3);
        if !local || peak <= self.threshold() || peak < self.memory {
            return;
        }
        self.memory = peak;
        let candidate = Candidate {
            end: end - frames.hop() as u64,
            strength: peak,
        };
        self.pending = match self.pending {
            Some(p) if candidate.end < p.end + self.gap => {
                Some(if peak > p.strength { candidate } else { p })
            }
            _ => Some(candidate),
        };
    }

    /// The mean half-wave-rectified rise of the log magnitudes since the frame before (that
    /// frame max-filtered over ±1 bin).
    fn flux_of(&mut self, mag: &[f32]) -> f32 {
        let (lo, hi) = (self.lo_bin, self.hi_bin);
        for (c, &m) in self.cur[lo..=hi].iter_mut().zip(&mag[lo..=hi]) {
            *c = (FLUX_GAMMA * m).ln_1p();
        }
        let mut sum = 0.0;
        for k in lo..=hi {
            let reference = self.prev[k - 1]
                .max(self.prev[k])
                .max(self.prev[(k + 1).min(hi)]);
            sum += (self.cur[k] - reference).max(0.0);
        }
        self.prev[lo..=hi].copy_from_slice(&self.cur[lo..=hi]);
        sum / (hi - lo + 1) as f32
    }

    /// The threshold now: the recent flux's median (frames before the first count as
    /// silence), scaled, plus the floor.
    fn threshold(&self) -> f32 {
        let n = FLUX_MEDIAN_FRAMES.min(HISTORY);
        let mut recent = [0.0f32; HISTORY];
        for (i, v) in recent.iter_mut().take(n.min(self.frames_seen)).enumerate() {
            *v = self.flux[(self.frames_seen - 1 - i) % HISTORY];
        }
        let recent = &mut recent[..n];
        recent.sort_unstable_by(f32::total_cmp);
        self.factor * recent[n / 2] + FLUX_OFFSET
    }

    /// The candidate placed in the waveform, or `None` if it is too quiet or too close to the
    /// last onset.
    fn place(&mut self, frames: &Frames, c: Candidate) -> Option<Onset> {
        let now = frames.end();
        // A swell under way: the onset is its start — or nothing, if it was told already (a tap
        // on a sweep still rising is heard with it).
        let swell = if self.swells {
            self.swell.start(now, frames.hop())
        } else {
            None
        };
        if let Some(start) = swell {
            if self.last_at.is_some_and(|last| start < last + self.gap) {
                return None;
            }
            // Handed on no later than `lag` after it began; its level the latest hop's.
            let hop = frames.hop();
            frames.copy(now - hop as u64, &mut self.seg[..hop]);
            let sum: f64 = self.seg[..hop].iter().map(|&x| f64::from(x).powi(2)).sum();
            return Some(Onset {
                at: start.max(now.saturating_sub(self.lag())),
                level_db: db(sum / hop as f64).round().clamp(-128.0, 127.0) as i8,
            });
        }
        let estimate = c.end.saturating_sub(self.coarse);
        let (before, after) = (self.before, self.after);
        let mut lo = estimate.saturating_sub(self.reach);
        if let Some(last) = self.last_at {
            lo = lo.max(last + self.gap);
        }
        // From `lo − before` to now, inside the scratch. Positions wrap (modulo 2⁶⁴, as the
        // ring reads them): just after the start, `first` is before sample 0, in the zeros.
        lo = lo.max(now.saturating_sub((self.seg.len() - before) as u64));
        let first = lo.wrapping_sub(before as u64);
        let n = now.wrapping_sub(first) as usize;
        if n < before + 2 * after {
            return None;
        }
        frames.copy(first, &mut self.seg[..n]);
        // energy[i] = Σ x² over the first i samples.
        let mut sum = 0.0f64;
        self.energy[0] = 0.0;
        for (i, &x) in self.seg[..n].iter().enumerate() {
            sum += f64::from(x) * f64::from(x);
            self.energy[i + 1] = sum;
        }
        let e = &self.energy[..=n];
        let mean_square = |from: usize, len: usize| (e[from + len] - e[from]) / len as f64;
        // The change point, its `before` longer than the lowest note's period (whose own
        // ripple is then no attack).
        let (best, best_ratio) = change_point(e, before, after, before, n - after);
        let split = if best_ratio >= f64::from(ATTACK_RATIO) {
            best
        } else {
            // A rise the waveform doesn't show (a note under a louder one ringing, a legato
            // change): the flux's own estimate, and a longer gap.
            if self
                .last_at
                .is_some_and(|last| estimate < last + self.quiet_gap)
            {
                return None;
            }
            estimate.clamp(lo, now - after as u64).wrapping_sub(first) as usize
        };
        // Its level: the 1 ms RMS's highest over the 20 ms from it.
        let rms = self.rms;
        let peak = (split.max(rms)..=(split + 2 * after).min(n - 1))
            .map(|i| mean_square(i + 1 - rms, rms))
            .fold(0.0f64, f64::max);
        let level = db(peak);
        if level < ONSET_MIN_DB {
            return None;
        }
        let at = first.wrapping_add(split as u64);
        if self.last_at.is_some_and(|last| at < last + self.gap) {
            return None;
        }
        Some(Onset {
            at,
            level_db: level.round().clamp(-128.0, 127.0) as i8,
        })
    }

    /// The threshold's factor on the recent flux's median: [`FLUX_FACTOR`], or a kind's own
    /// ([`KIT_FLUX_FACTOR`](super::KIT_FLUX_FACTOR)).
    pub fn set_factor(&mut self, factor: f32) {
        self.factor = factor;
    }

    /// Whether it listens for swells too (a kit's brush sweeps).
    pub fn set_swells(&mut self, swells: bool) {
        self.swells = swells;
    }

    /// Forgets everything heard.
    pub fn reset(&mut self) {
        self.swell.reset();
        self.prev.fill(0.0);
        self.flux = [0.0; HISTORY];
        self.frames_seen = 0;
        self.memory = 0.0;
        self.pending = None;
        self.last_at = None;
    }
}

/// The change point of the signal whose running energies are `energy` (`energy[i]` the sum of
/// the squares of its first `i` samples): the `i` in `from..=to` where the mean square of the
/// `after` samples from `i` is the most times that of the `before` samples up to it, and how
/// many times. `from ≥ before` and `to + after < energy.len()`.
pub(crate) fn change_point(
    energy: &[f64],
    before: usize,
    after: usize,
    from: usize,
    to: usize,
) -> (usize, f64) {
    // A floor under the quietest input (−100 dBFS), so digital silence divides.
    const FLOOR: f64 = 1e-10;
    let mean_square = |at: usize, len: usize| (energy[at + len] - energy[at]) / len as f64;
    let (mut best, mut best_ratio) = (from, 0.0f64);
    for i in from..=to {
        let ratio = (mean_square(i, after) + FLOOR) / (mean_square(i - before, before) + FLOOR);
        if ratio > best_ratio {
            best_ratio = ratio;
            best = i;
        }
    }
    (best, best_ratio)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn energy_of(x: &[f32]) -> Vec<f64> {
        let mut e = vec![0.0];
        for &v in x {
            e.push(e.last().unwrap() + f64::from(v) * f64::from(v));
        }
        e
    }

    /// The change point is the sample a tone starts on, out of silence or over a quieter tail.
    #[test]
    fn the_change_point_is_where_the_energy_steps_up() {
        let rate = 48_000.0f32;
        let tone = |i: usize| (2.0 * std::f32::consts::PI * 110.0 * i as f32 / rate).sin();
        let mut x = vec![0.0f32; 4_800];
        for (i, v) in x[2_000..].iter_mut().enumerate() {
            *v = 0.5 * tone(i);
        }
        let (at, ratio) = change_point(&energy_of(&x), 1_440, 480, 1_440, 4_800 - 480);
        assert!(at.abs_diff(2_000) <= 2, "{at}");
        assert!(ratio > 1e6);
        // Over a tail at a quarter of its level: still there, by a smaller ratio.
        for (i, v) in x[..2_000].iter_mut().enumerate() {
            *v = 0.125 * tone(i + 7);
        }
        let (at, ratio) = change_point(&energy_of(&x), 1_440, 480, 1_440, 4_800 - 480);
        assert!(at.abs_diff(2_000) <= 48, "within a millisecond: {at}");
        assert!(ratio > f64::from(ATTACK_RATIO), "{ratio}");
    }
}
