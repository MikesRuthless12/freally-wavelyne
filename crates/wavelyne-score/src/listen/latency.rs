//! Latency calibration (FR-162): how long a sound takes from leaving Handscore to coming back in
//! — the output's buffers, the interface, a cable or the air, the input's buffers.
//!
//! - **The click** is the metronome's: [`click_at`] its pitch from phase 0 under a squared 30 ms
//!   fade, sample by sample — the downbeat's at 1.6 kHz, every other beat's at 1 kHz — and
//!   `plugin/src/metronome.rs` plays exactly this. The calibration's is the downbeat's
//!   ([`click`]).
//! - **Finding it** ([`ClickFinder`]): a matched filter — the input against the click's first
//!   5 ms in phase and in quadrature, so its output is the click's envelope whatever phase the
//!   loop turns it by — every quarter millisecond; a click where it stands
//!   [`CLICK_SNR`](super::CLICK_SNR) times over its own running noise floor and looks like the
//!   click (normalised correlation at least [`CLICK_CORRELATION`](super::CLICK_CORRELATION)).
//!   Then placed to the sample at the waveform's change point near the filter's peak, so the
//!   direct sound counts, not a louder reflection a few milliseconds behind it.
//! - **The number** ([`measure`]): each click sent paired with the first found 0–500 ms after
//!   it, the median of the delays once those more than three median deviations out are
//!   dropped; refused with fewer than six of eight found. [`play_along`] is the fallback: a
//!   learner's onsets against the click.
//! - **The metronome's click come back** ([`only_the_click`], Live Listening decision 9): an
//!   onset heard where a metronome click comes back is dropped when the input there is that
//!   click and nothing more — a clap, a stroke or a syllable on the click is the learner's.

use super::frames::{samples, Frames};
use super::onsets::change_point;
use super::{ATTACK_RATIO, CLICK_CORRELATION, CLICK_MIN_DB, CLICK_SNR};

/// The metronome's clicks' pitches (Hz), a fifth apart: the downbeat's and every other beat's —
/// what live listening tells a click come back by.
pub const DOWNBEAT_HZ: f32 = 1_600.0;
pub const BEAT_HZ: f32 = 1_000.0;
/// The calibration's click: the downbeat's pitch (Hz); and every click's length (ms).
pub const CLICK_HZ: f32 = DOWNBEAT_HZ;
pub const CLICK_MS: f32 = 30.0;
/// The matched filter's length (ms): the click's first 5 ms.
const TEMPLATE_MS: f32 = 5.0;
/// The filter's stride (ms).
const STEP_MS: f32 = 0.25;
/// After a click, the next is looked for this much later (ms).
const DEAD_MS: f32 = 100.0;
/// The noise floor rises at most this fast (dB/s).
const FLOOR_RISE_DB_PER_S: f32 = 6.0;
/// A sent click and the one found come back within this (ms).
const PAIR_MS: f32 = 500.0;
/// A play-along onset may come this early (ms).
const EARLY_MS: f32 = 150.0;
/// Around an onset, [`only_the_click`] looks for the click this far either side of it (ms; an
/// onset is placed to a millisecond or two), every [`STEP_MS`] …
const SLACK_MS: f32 = 3.0;
/// … reads what sounded before it over this long (ms), ending this far (ms) before the earliest
/// the click may start …
const BEFORE_MS: f32 = 20.0;
const GAP_MS: f32 = 1.0;
/// … and fits the click in this many pieces, its pitch's amplitude and phase free in each: a
/// room's reflections are the click's own pitch a little later, and go with it (in six, the
/// `loopback-click` room leaves at most 9 % of the click; a clap as loud as the click, 45 %).
const PIECES: usize = 6;
/// With the click taken away, what is left is at most this many times what sounded before
/// (the same noise, a note still ringing) …
const LEFT_BEFORE: f64 = 2.0;
/// … plus this share of the click (what a speaker and a room add to it).
const LEFT_CLICK: f64 = 0.25;

/// Sample `n` of the calibration click at `rate`, at full scale (0 past its end).
pub fn click(rate: f32, n: usize) -> f32 {
    click_at(CLICK_HZ, rate, n)
}

/// Sample `n` of the metronome's click at `hz` at `rate`, at full scale (0 past its end).
pub fn click_at(hz: f32, rate: f32, n: usize) -> f32 {
    carrier(hz, rate, n).sin() as f32 * fade(rate, n)
}

/// The click's phase at sample `n` at `hz` (radians from 0).
fn carrier(hz: f32, rate: f32, n: usize) -> f64 {
    2.0 * std::f64::consts::PI * f64::from(hz) * n as f64 / f64::from(rate)
}

/// The click's length at `rate` (samples).
pub fn click_length(rate: f32) -> usize {
    ((CLICK_MS / 1_000.0) * rate).max(1.0) as usize
}

/// The click's squared fade at sample `n` (1 at its start, 0 at its end and after).
fn fade(rate: f32, n: usize) -> f32 {
    let len = click_length(rate);
    if n >= len {
        return 0.0;
    }
    let f = (len - n) as f32 / len as f32;
    f * f
}

/// A latency measured: the median (ms), the spread of the delays kept (their range, ms), and
/// how many clicks (or play-along onsets) were paired.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Latency {
    pub ms: f32,
    pub spread_ms: f32,
    pub found: usize,
}

/// The calibration clicks in an input, as they come back.
pub struct ClickFinder {
    step: usize,
    /// The template in phase and in quadrature, and its energy.
    sin_t: Vec<f32>,
    cos_t: Vec<f32>,
    energy_t: f32,
    /// The next alignment the filter reads (a click starting there).
    next: u64,
    seg: Vec<f32>,
    around: Vec<f32>,
    energy: Vec<f64>,
    /// The filter's noise floor (as a click's amplitude), its rise each hop, and the least
    /// amplitude a click has.
    floor: f32,
    rise: f32,
    minimum: f32,
    hop_sum: f32,
    hop_count: u32,
    /// The filter's peak so far over a click: where, and how high.
    peak: Option<(u64, f32)>,
    dead: u64,
    dead_until: u64,
    /// The change point's windows (samples).
    before: usize,
    after: usize,
}

impl ClickFinder {
    /// A finder at `rate` fed every `hop` samples. Allocates.
    pub fn new(rate: f32, hop: usize) -> Self {
        let ms = |m: f32| samples(m, rate).max(1);
        let len = ms(TEMPLATE_MS);
        let step = ms(STEP_MS);
        let sin_t: Vec<f32> = (0..len).map(|n| click(rate, n)).collect();
        let cos_t: Vec<f32> = (0..len)
            .map(|n| carrier(CLICK_HZ, rate, n).cos() as f32 * fade(rate, n))
            .collect();
        let energy_t = sin_t.iter().map(|v| v * v).sum::<f32>();
        let before = ms(5.0);
        let after = ms(1.0);
        let around = 2 * len + before + after;
        Self {
            step,
            sin_t,
            cos_t,
            energy_t,
            next: 0,
            seg: vec![0.0; hop + 2 * len + 2 * step],
            around: vec![0.0; around],
            energy: vec![0.0; around + 1],
            floor: 1e-6,
            rise: 10f32.powf(FLOOR_RISE_DB_PER_S / 20.0 * hop as f32 / rate),
            minimum: 10f32.powf(CLICK_MIN_DB / 20.0),
            hop_sum: 0.0,
            hop_count: 0,
            peak: None,
            dead: ms(DEAD_MS) as u64,
            dead_until: 0,
            before,
            after,
        }
    }

    /// How many past samples it reads.
    pub fn history(&self) -> usize {
        self.seg.len() + self.around.len()
    }

    /// One hop: `frames` holds the input up to its end. Each click it is now sure of goes to
    /// `out` as the sample it came back on.
    pub fn hop(&mut self, frames: &Frames, out: &mut impl FnMut(u64)) {
        let end = frames.end();
        let len = self.sin_t.len() as u64;
        if self.next + len > end {
            return;
        }
        let step = self.step as u64;
        let count = ((end - len - self.next) / step + 1) as usize;
        let span = (count - 1) * self.step + self.sin_t.len();
        let span = span.min(self.seg.len());
        let count = count.min((span - self.sin_t.len()) / self.step + 1);
        frames.copy(self.next, &mut self.seg[..span]);
        for j in 0..count {
            let at = self.next + (j * self.step) as u64;
            let (amp, rho) = {
                let w = &self.seg[j * self.step..j * self.step + self.sin_t.len()];
                let (mut i, mut q, mut e) = (0.0f32, 0.0f32, 0.0f32);
                for ((x, s), c) in w.iter().zip(&self.sin_t).zip(&self.cos_t) {
                    i += x * s;
                    q += x * c;
                    e += x * x;
                }
                let r = i.hypot(q);
                (
                    r / self.energy_t,
                    r / (self.energy_t.sqrt() * e.sqrt()).max(1e-12),
                )
            };
            self.hop_sum += amp;
            self.hop_count += 1;
            self.consider(frames, at, amp, rho, out);
        }
        self.next += (count * self.step) as u64;
        // The floor: down at once to a quieter hop, up slowly.
        let mean = self.hop_sum / self.hop_count.max(1) as f32;
        self.floor = if mean < self.floor {
            mean.max(1e-6)
        } else {
            (self.floor * self.rise).min(mean)
        };
        self.hop_sum = 0.0;
        self.hop_count = 0;
    }

    fn consider(
        &mut self,
        frames: &Frames,
        at: u64,
        amp: f32,
        rho: f32,
        out: &mut impl FnMut(u64),
    ) {
        let len = self.sin_t.len() as u64;
        match self.peak {
            None => {
                let threshold = (CLICK_SNR * self.floor).max(self.minimum);
                if at >= self.dead_until && amp >= threshold && rho >= CLICK_CORRELATION {
                    self.peak = Some((at, amp));
                }
            }
            Some((best, high)) => {
                if amp > high {
                    self.peak = Some((at, amp));
                } else if at > best + len {
                    self.peak = None;
                    let found = self.place(frames, best);
                    self.dead_until = found + self.dead;
                    out(found);
                }
            }
        }
    }

    /// The click whose filter peaked at `best`, placed at the waveform's change point from a
    /// template's length before the peak to a quarter after it.
    fn place(&mut self, frames: &Frames, best: u64) -> u64 {
        let len = self.sin_t.len();
        let from = best.saturating_sub(len as u64);
        let first = from.saturating_sub(self.before as u64);
        let lo = (from - first) as usize;
        let n = (lo + len + len / 4 + self.after).min(self.around.len());
        frames.copy(first, &mut self.around[..n]);
        let mut sum = 0.0f64;
        self.energy[0] = 0.0;
        for (i, &x) in self.around[..n].iter().enumerate() {
            sum += f64::from(x) * f64::from(x);
            self.energy[i + 1] = sum;
        }
        let lo = lo.max(self.before);
        let hi = n - self.after;
        if lo > hi {
            return best;
        }
        let (i, ratio) = change_point(&self.energy[..=n], self.before, self.after, lo, hi);
        if ratio >= f64::from(ATTACK_RATIO) {
            first + i as u64
        } else {
            best
        }
    }

    /// Forgets everything heard.
    pub fn reset(&mut self) {
        self.next = 0;
        self.floor = 1e-6;
        self.hop_sum = 0.0;
        self.hop_count = 0;
        self.peak = None;
        self.dead_until = 0;
    }
}

/// The latency from clicks `sent` (output samples) and clicks `found` coming back (input
/// samples on the same clock) at `rate`: each sent click paired with the first found 0–500 ms
/// after it. `None` with fewer than three in four found (six of eight).
pub fn measure(sent: &[u64], found: &[u64], rate: f32) -> Option<Latency> {
    let window = (PAIR_MS / 1_000.0 * rate) as u64;
    let mut found: Vec<u64> = found.to_vec();
    found.sort_unstable();
    let mut sent: Vec<u64> = sent.to_vec();
    sent.sort_unstable();
    let mut delays = Vec::with_capacity(sent.len());
    let mut j = 0;
    for &s in &sent {
        while j < found.len() && found[j] < s {
            j += 1;
        }
        if let Some(&f) = found.get(j) {
            if f - s <= window {
                delays.push((f - s) as f32 / rate * 1_000.0);
                j += 1;
            }
        }
    }
    robust(delays, sent.len())
}

/// The fallback: a learner's `onsets` played along with `clicks` (both in input samples, the
/// clicks as heard) at `rate` — each click paired with the first onset from 150 ms before it
/// to 500 ms after (and before the next click's own reach); the same median and refusal as
/// [`measure`].
pub fn play_along(clicks: &[u64], onsets: &[u64], rate: f32) -> Option<Latency> {
    let early = (EARLY_MS / 1_000.0 * rate) as u64;
    let late = (PAIR_MS / 1_000.0 * rate) as u64;
    let mut onsets: Vec<u64> = onsets.to_vec();
    onsets.sort_unstable();
    let mut clicks: Vec<u64> = clicks.to_vec();
    clicks.sort_unstable();
    let mut offsets = Vec::with_capacity(clicks.len());
    let mut j = 0;
    for (k, &c) in clicks.iter().enumerate() {
        let from = c.saturating_sub(early);
        let to = clicks
            .get(k + 1)
            .map_or(c + late, |&next| (c + late).min(next.saturating_sub(early)));
        while j < onsets.len() && onsets[j] < from {
            j += 1;
        }
        if let Some(&o) = onsets.get(j) {
            if o < to {
                offsets.push((o as f64 - c as f64) as f32 / rate * 1_000.0);
                j += 1;
            }
        }
    }
    robust(offsets, clicks.len())
}

/// The median of `delays` once those more than three median absolute deviations from it are
/// dropped; `None` with fewer than three in four of `asked` found.
fn robust(mut delays: Vec<f32>, asked: usize) -> Option<Latency> {
    let need = (asked * 3).div_ceil(4).max(1);
    let found = delays.len();
    if found < need {
        return None;
    }
    let middle = median(&mut delays);
    let mut deviations: Vec<f32> = delays.iter().map(|d| (d - middle).abs()).collect();
    // A floor under the deviation: a tenth of a millisecond is no outlier.
    let mad = median(&mut deviations).max(0.1);
    // At least half lie within one deviation, so something is always kept.
    let mut kept: Vec<f32> = delays
        .into_iter()
        .filter(|d| (d - middle).abs() <= 3.0 * mad)
        .collect();
    let ms = median(&mut kept);
    let spread_ms = kept.last().copied().unwrap_or(ms) - kept.first().copied().unwrap_or(ms);
    Some(Latency {
        ms,
        spread_ms,
        found,
    })
}

/// The median of `values` (sorted in place; the mean of the middle two when even).
pub(crate) fn median(values: &mut [f32]) -> f32 {
    values.sort_unstable_by(f32::total_cmp);
    let n = values.len();
    if n.is_multiple_of(2) {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    } else {
        values[n / 2]
    }
}

/// What [`only_the_click`] reads around an onset at `rate`: how many samples before it, and how
/// many from it on.
pub fn click_reach(rate: f32) -> (usize, usize) {
    let ms = |m: f32| samples(m, rate).max(1);
    let slack = ms(SLACK_MS);
    (
        slack + ms(GAP_MS) + ms(BEFORE_MS),
        slack + click_length(rate),
    )
}

/// Whether `heard` — the input around an onset at `rate`, [`click_reach`]'s samples before it
/// and from it on — is a metronome click at `hz` come back and nothing more (Live Listening
/// decision 9).
///
/// The click's own waveform (its pitch under its squared fade, the phase whatever the loop
/// turned it to) is fitted where it takes away the most, within a few milliseconds of the onset.
/// It is only the click when the click stands over what sounded just before, and what is left
/// once it is taken away is no more than what sounded before and a little of the click's own.
/// A clap, a stroke, a syllable or a key on the click leaves its own sound behind — none of it
/// the click's pitch under the click's fade — and is the learner's.
pub fn only_the_click(heard: &[f32], hz: f32, rate: f32) -> bool {
    click_parts(heard, hz, rate).is_some_and(|(click, before, left)| {
        click > before && left <= LEFT_BEFORE * before + LEFT_CLICK * click
    })
}

/// [`only_the_click`]'s measures, each over the click's length: the energy the click takes away
/// where it takes away the most, the energy of what sounded before, and what is left. `None`
/// when `heard` is too short.
fn click_parts(heard: &[f32], hz: f32, rate: f32) -> Option<(f64, f64, f64)> {
    let (onset, from) = click_reach(rate);
    if heard.len() < onset + from || hz <= 0.0 {
        return None;
    }
    let ms = |m: f32| samples(m, rate).max(1);
    let (slack, before, step) = (ms(SLACK_MS), ms(BEFORE_MS), ms(STEP_MS));
    let len = click_length(rate);
    let (mut click, mut all) = (0.0, 0.0);
    for at in (onset - slack..=onset + slack).step_by(step) {
        let (fitted, energy) = fit(&heard[at..at + len], hz, rate);
        if fitted > click {
            (click, all) = (fitted, energy);
        }
    }
    let earlier: f64 = heard[..before]
        .iter()
        .map(|&x| f64::from(x) * f64::from(x))
        .sum();
    Some((click, earlier * len as f64 / before as f64, all - click))
}

/// How much of `window` — a click's length of input from where the click would start — the
/// click at `hz` takes away, fitted in [`PIECES`] (least squares, its pitch's amplitude and
/// phase free in each); and all the window's energy.
fn fit(window: &[f32], hz: f32, rate: f32) -> (f64, f64) {
    let len = window.len();
    let turn = std::f64::consts::TAU * f64::from(hz) / f64::from(rate);
    let (turn_cos, turn_sin) = (turn.cos(), turn.sin());
    // The click's phase, turned a sample at a time.
    let (mut cos, mut sin) = (1.0f64, 0.0f64);
    let (mut fitted, mut energy) = (0.0, 0.0);
    let piece = len.div_ceil(PIECES);
    for (k, chunk) in window.chunks(piece).enumerate() {
        let (mut xs, mut xc, mut ss, mut cc, mut sc) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (i, &x) in chunk.iter().enumerate() {
            let f = (len - k * piece - i) as f64 / len as f64;
            let (s, c, x) = (sin * f * f, cos * f * f, f64::from(x));
            xs += x * s;
            xc += x * c;
            ss += s * s;
            cc += c * c;
            sc += s * c;
            energy += x * x;
            (cos, sin) = (
                cos * turn_cos - sin * turn_sin,
                sin * turn_cos + cos * turn_sin,
            );
        }
        let det = ss * cc - sc * sc;
        if det > f64::EPSILON * ss * cc {
            fitted += (cc * xs * xs - 2.0 * sc * xs * xc + ss * xc * xc) / det;
        }
    }
    (fitted, energy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_click_is_the_metronomes_downbeat() {
        let rate = 48_000.0;
        assert_eq!(click(rate, 0), 0.0);
        let peak = (0..1_440).map(|n| click(rate, n).abs()).fold(0.0, f32::max);
        assert!(peak > 0.9 && peak <= 1.0);
        assert_eq!(click(rate, 1_440), 0.0);
    }

    #[test]
    fn measure_pairs_and_takes_the_median() {
        let rate = 48_000.0;
        let sent: Vec<u64> = (0..8).map(|k| 10_000 + k * 24_000).collect();
        let found: Vec<u64> = sent.iter().map(|s| s + 480).collect();
        let l = measure(&sent, &found, rate).unwrap();
        assert!((l.ms - 10.0).abs() < 1e-3 && l.spread_ms == 0.0 && l.found == 8);
        // An outlier is dropped; a stray click before the first is ignored.
        let mut found = found.clone();
        found[3] += 4_800;
        found.push(5_000);
        let l = measure(&sent, &found, rate).unwrap();
        assert!((l.ms - 10.0).abs() < 1e-3, "{l:?}");
        // Six of eight is enough; five is not.
        assert!(measure(&sent, &found[..6], rate).is_some());
        assert_eq!(measure(&sent, &found[..5], rate), None);
        // Nothing back within 500 ms is nothing found (clicks two seconds apart, 625 ms late).
        let sparse: Vec<u64> = (0..8).map(|k| k * 96_000).collect();
        let late: Vec<u64> = sparse.iter().map(|s| s + 30_000).collect();
        assert_eq!(measure(&sparse, &late, rate), None);
    }

    #[test]
    fn play_along_takes_the_learners_median_offset() {
        let rate = 48_000.0;
        let clicks: Vec<u64> = (0..8).map(|k| 48_000 + k * 24_000).collect();
        // Early and late around +40 ms.
        let jitter = [-3i64, 2, 0, 4, -1, 1, -2, 3];
        let onsets: Vec<u64> = clicks
            .iter()
            .zip(jitter)
            .map(|(&c, j)| (c as i64 + 1_920 + j * 48) as u64)
            .collect();
        let l = play_along(&clicks, &onsets, rate).unwrap();
        assert!((l.ms - 40.5).abs() < 1.1, "{l:?}");
        assert_eq!(play_along(&clicks, &onsets[..4], rate), None);
    }

    // ── The metronome's click come back (Live Listening decision 9) ──────────────────────────

    /// The input around `onset` as [`only_the_click`] reads it.
    fn around(x: &[f32], onset: usize, rate: f32) -> &[f32] {
        let (before, after) = click_reach(rate);
        &x[onset - before..onset + after]
    }

    /// The click at `hz` into `x` from `at`, `gain` loud, with two reflections behind it (2 ms
    /// and 7 ms later, 6 dB and 10 dB down): a speaker across a room.
    fn sound_click(x: &mut [f32], at: usize, hz: f32, gain: f32, rate: f32) {
        let ms = |m: f32| (m * rate / 1_000.0) as usize;
        for (delay, g) in [(0, 1.0), (ms(2.0), 0.5), (ms(7.0), 0.32)] {
            for n in 0..click_length(rate) {
                x[at + delay + n] += gain * g * click_at(hz, rate, n);
            }
        }
    }

    /// A clap into `x` from `at`: 30 ms of seeded noise dying away, `gain` at its start.
    fn clap(x: &mut [f32], at: usize, gain: f32, rate: f32, seed: &mut u32) {
        let (len, tau) = (click_length(rate), 0.008 * rate);
        for (i, v) in x[at..].iter_mut().take(len).enumerate() {
            *seed ^= *seed << 13;
            *seed ^= *seed >> 17;
            *seed ^= *seed << 5;
            let noise = *seed as f32 / u32::MAX as f32 - 0.5;
            *v += noise * gain * (-(i as f32) / tau).exp();
        }
    }

    /// The calibration's own clicks come back through a speaker's and a microphone's band, a
    /// room and noise (`loopback-click`): each is only the click — placed a millisecond early or
    /// two late, as an onset is — and only at its own pitch; a clap on it, or 20 ms behind it
    /// (one onset with it), is the learner's.
    #[test]
    fn the_click_come_back_is_only_the_click_and_a_clap_on_it_is_not() {
        let mut seed = 9u32;
        for rate in [44_100.0, 48_000.0] {
            for name in [
                "loopback-click-3ms",
                "loopback-click-37.5ms",
                "loopback-click-300ms",
            ] {
                let f = wavelyne_listensynth::fixture(name, rate).unwrap();
                let latency = f.truth.latency_samples.unwrap() as usize;
                let ms = |m: f32| (m * rate / 1_000.0) as usize;
                for &sent in &f.truth.clicks_sent {
                    let back = sent as usize + latency;
                    for onset in [back - ms(1.0), back, back + ms(2.0)] {
                        assert!(
                            only_the_click(around(&f.samples, onset, rate), CLICK_HZ, rate),
                            "{name} at {rate}: the click back on {back}, its onset on {onset}"
                        );
                    }
                    assert!(
                        !only_the_click(around(&f.samples, back, rate), 1_000.0, rate),
                        "{name}: not the beat's click"
                    );
                    for late in [0.0, 20.0] {
                        let mut x = f.samples.clone();
                        clap(&mut x, back + ms(late), 0.8, rate, &mut seed);
                        assert!(
                            !only_the_click(around(&x, back, rate), CLICK_HZ, rate),
                            "{name} at {rate}: a clap {late} ms after the click on {back}"
                        );
                    }
                }
            }
        }
    }

    /// A key, a stroke or a sung note struck on the click — or alone where a click would be,
    /// even a key at the click's own pitch — is the learner's; the click over a key still
    /// ringing is only the click.
    #[test]
    fn a_key_a_stroke_or_a_voice_on_the_click_is_not_only_the_click() {
        use wavelyne_listensynth::{piano, studio_hit, voice};
        let rate = 48_000.0;
        let at = 24_000;
        // Keys about the beat's pitch (B5, C6) and the downbeat's (G6, G♯6), and middle C.
        for (midi, hz) in [
            (83, 1_000.0),
            (84, 1_000.0),
            (91, 1_600.0),
            (92, 1_600.0),
            (60, 1_000.0),
        ] {
            let mut x = piano(&[(at as u64, 24_000, midi, 100)], rate, true, 5);
            assert!(
                !only_the_click(around(&x, at, rate), hz, rate),
                "the key {midi} alone"
            );
            sound_click(&mut x, at, hz, 0.3, rate);
            assert!(
                !only_the_click(around(&x, at, rate), hz, rate),
                "the key {midi} on the click"
            );
        }
        // The beat's click on a key struck half a second before, still ringing.
        let mut x = piano(&[(at as u64, 72_000, 60, 90)], rate, true, 3);
        sound_click(&mut x, 2 * at, 1_000.0, 0.3, rate);
        assert!(only_the_click(around(&x, 2 * at, rate), 1_000.0, rate));
        // The kit's strokes, each alone and on the downbeat's click (a speaker's click at the
        // kit's microphone, well under the kit).
        for sound in ["kick", "snare", "hat_closed"] {
            let (mut x, hit) = studio_hit(sound, 1, 0, rate).unwrap();
            let hit = hit as usize;
            assert!(
                !only_the_click(around(&x, hit, rate), 1_600.0, rate),
                "{sound}"
            );
            sound_click(&mut x, hit, 1_600.0, 0.1, rate);
            assert!(
                !only_the_click(around(&x, hit, rate), 1_600.0, rate),
                "{sound} on the click"
            );
        }
        // A sung A4 beginning on the beat's click.
        let mut x = voice(&[(at as u64, 24_000, 69)], rate, 2);
        sound_click(&mut x, at, 1_000.0, 0.3, rate);
        assert!(!only_the_click(around(&x, at, rate), 1_000.0, rate));
        // And the click alone, through its reflections, at either pitch.
        for hz in [1_000.0, 1_600.0] {
            let mut x = vec![0.0; 2 * at];
            sound_click(&mut x, at, hz, 0.3, rate);
            assert!(only_the_click(around(&x, at, rate), hz, rate), "{hz}");
        }
    }
}
