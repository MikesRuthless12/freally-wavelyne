//! The reverb return (TASK-402, FR-177): Handscore's own algorithmic reverb, what comes back from
//! every strip's reverb send, 100 % wet. A return carries no dry sound, so there is no mix knob.
//!
//! **The algorithm**, a feedback delay network (after Stautner–Puckette and Jot):
//!
//! 1. the input summed to mono (`(left + right) / 2`) and held back by the pre-delay (read
//!    between samples, so it glides);
//! 2. smeared by four all-passes in series (4.8, 3.6, 12.7 and 9.3 ms; gains 0.75, 0.75, 0.625,
//!    0.625, Dattorro's), so the network starts from a wash rather than a click;
//! 3. fed, with seeded signs (four +, four −), into eight delay lines whose lengths are different
//!    prime numbers of samples (so mutually prime): 44 … 100 ms at size 1, a fifth of that at
//!    size 0. Each line's output is scaled by `g_i = 10^(−3·len_i / (decay_s·fs))` — exactly the
//!    loss `decay_s` asks for over its length, −60 dB after `decay_s` whatever path the sound
//!    takes — and low-passed by its damping filter;
//! 4. mixed by a Householder matrix (`I − 2/8 · 11ᵀ`: orthogonal, it moves energy between the
//!    lines and loses none) and written back;
//! 5. the left output from the even lines, the right from the odd ones (seeded signs), so the
//!    two sides are decorrelated; then the width, by mid and side.
//!
//! **Damping.** A one-pole low-pass in every line, unity at DC, at `damping_hz`; from 16 kHz up
//! it fades out, and at 20 kHz there is none. So with damping at 20 kHz every frequency decays
//! in `decay_s`. With damping on, the highs die faster, and — a one-pole being gentle — the mids
//! a little faster too: a broadband measurement then reads shorter than `decay_s`.
//!
//! **Changes.** The decay and the damping glide (≈ 30 ms; the gains and the pole recomputed every
//! 32 samples while they move, counted across blocks so any block lengths give the same bits);
//! so do the pre-delay (its read moving, a slight pitch bend while it does) and the width. A size
//! change crossfades: every line also reads at its new length and the output fades from the old
//! reads to the new over 30 ms, so the room changes with no click and no pitch bend. A change made
//! during a fade waits for it to end.
//!
//! **Deterministic.** The seed (given at [`Reverb::new`]) chooses the signs; there is no
//! modulation, so the same seed and input give the same bits every time.
//!
//! **Settings** ([`ReverbSettings`]): size 0 … 1, decay 0.2 … 12 s, pre-delay 0 … 200 ms,
//! damping 1000 … 20 000 Hz, width 0 … 1 (0 mono, 1 as the network made it).
//!
//! **Bypass:** none — the return is the effect; a send at −∞ is its bypass.
//!
//! **Latency:** none. The pre-delay is part of the sound, not a delay the mixer compensates.

use crate::delay::tap;
use crate::util::{flush, held, time_coefficient, Glide, Rng, FLOOR_DB, GLIDE_MS};
use crate::Processor;

/// The network's lines.
const LINES: usize = 8;

/// The lines' lengths at size 1, ms, rising; each is made the next prime number of samples, all
/// different. The left output takes the even ones, the right the odd ones.
const LINE_MS: [f32; LINES] = [43.7, 51.3, 59.9, 67.1, 73.9, 83.3, 91.1, 99.7];

/// The input diffusers' lengths, ms, and gains.
const DIFFUSER_MS: [f32; 4] = [4.771, 3.595, 12.735, 9.307];
const DIFFUSER_GAIN: [f32; 4] = [0.75, 0.75, 0.625, 0.625];

/// The longest pre-delay, ms.
const MAX_PREDELAY_MS: f32 = 200.0;

/// The damping filter fades out from here up, and is gone at the top of its range.
const DAMPING_FADE_HZ: f32 = 16_000.0;
const DAMPING_OFF_HZ: f32 = 20_000.0;

/// What goes into each line (times its sign), and what each line gives the output.
const IN_GAIN: f32 = 0.5;
const OUT_GAIN: f32 = 0.5;

/// How often (samples) a gliding decay or damping recomputes the gains and the pole.
const REDESIGN_EVERY: usize = 32;

/// The tail reading's time constant, ms.
const TAIL_MS: f32 = 100.0;

/// The reverb return's card.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct ReverbSettings {
    /// The room: 0 small (lines a fifth as long), 1 a hall.
    pub size: f32,
    /// The time to fall 60 dB, seconds (0.2 … 12), with damping off.
    pub decay_s: f32,
    /// The wait before the reverb starts, ms (0 … 200).
    pub predelay_ms: f32,
    /// Where the tail's highs start to die faster, Hz (1000 … 20 000; 20 000 is no damping).
    pub damping_hz: f32,
    /// 0 mono, 1 the network's full width.
    pub width: f32,
}

impl Default for ReverbSettings {
    fn default() -> Self {
        Self {
            size: 0.5,
            decay_s: 2.0,
            predelay_ms: 20.0,
            damping_hz: 8000.0,
            width: 1.0,
        }
    }
}

impl ReverbSettings {
    /// Every field held to its range; one that is not a finite number is its default.
    pub fn clamped(self) -> Self {
        let d = Self::default();
        Self {
            size: held(self.size, 0.0, 1.0, d.size),
            decay_s: held(self.decay_s, 0.2, 12.0, d.decay_s),
            predelay_ms: held(self.predelay_ms, 0.0, MAX_PREDELAY_MS, d.predelay_ms),
            damping_hz: held(self.damping_hz, 1000.0, DAMPING_OFF_HZ, d.damping_hz),
            width: held(self.width, 0.0, 1.0, d.width),
        }
    }
}

/// The ideal envelope the card draws, dB at `t_s` seconds after the sound: nothing
/// ([`FLOOR_DB`]) until the pre-delay, then 0 dB falling to −60 dB `decay_s` later, held at the
/// floor.
pub fn decay_db(settings: &ReverbSettings, t_s: f32) -> f32 {
    let s = settings.clamped();
    let after = t_s - s.predelay_ms / 1000.0;
    if after.is_nan() || after < 0.0 {
        return FLOOR_DB;
    }
    (-60.0 * after / s.decay_s).max(FLOOR_DB)
}

fn is_prime(n: usize) -> bool {
    if n < 4 {
        return n >= 2;
    }
    if n.is_multiple_of(2) {
        return false;
    }
    let mut d = 3;
    while d * d <= n {
        if n.is_multiple_of(d) {
            return false;
        }
        d += 2;
    }
    true
}

/// The lines' lengths at `size` and `rate`, samples: [`LINE_MS`] scaled from a fifth (size 0) to
/// all of it (size 1), each the next prime above the last. Never allocates; never longer at a
/// smaller size, so the buffers built for size 1 hold every size.
fn lengths(size: f32, rate: f32) -> [usize; LINES] {
    let scale = 0.2 + 0.8 * size;
    let mut out = [0; LINES];
    let mut least = 2;
    for (slot, ms) in out.iter_mut().zip(LINE_MS) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let wanted = (ms * scale * rate / 1000.0).round() as usize;
        let mut n = wanted.max(least);
        while !is_prime(n) {
            n += 1;
        }
        *slot = n;
        least = n + 1;
    }
    out
}

/// A line's gain per pass: the decay's loss over `len` samples.
fn line_gain(len: usize, decay_s: f32, rate: f32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let len = len as f32;
    10f32.powf(-3.0 * len / (decay_s * rate))
}

/// The damping filter's pole at `hz`: a one-pole's, faded to none from 16 kHz to 20 kHz.
fn damping_pole(hz: f32, rate: f32) -> f32 {
    let pole = (-std::f32::consts::TAU * hz / rate).exp();
    let fade = ((DAMPING_OFF_HZ - hz) / (DAMPING_OFF_HZ - DAMPING_FADE_HZ)).clamp(0.0, 1.0);
    pole * fade
}

/// The pre-delay at `ms`, samples.
fn predelay_samples(ms: f32, rate: f32) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let samples = (f64::from(ms) * f64::from(rate) / 1000.0) as f32;
    samples
}

/// The crossfade of a size change, samples (the glide's 30 ms).
fn fade_len(rate: f32) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let len = (GLIDE_MS * 0.001 * rate).round().max(1.0) as usize;
    len
}

/// Four +1 and four −1 in a seeded order.
fn shuffled_signs(rng: &mut Rng) -> [f32; LINES] {
    let mut signs = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0];
    for i in (1..LINES).rev() {
        #[allow(clippy::cast_possible_truncation)]
        let j = (rng.next_u64() % (i as u64 + 1)) as usize;
        signs.swap(i, j);
    }
    signs
}

/// A Schroeder all-pass: `w = x + g·w[n−M]`, `y = w[n−M] − g·w`.
#[derive(Clone, Debug)]
struct Diffuser {
    buffer: Vec<f32>,
    at: usize,
    gain: f32,
}

impl Diffuser {
    fn new(ms: f32, gain: f32, rate: f32) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let len = (ms * rate / 1000.0).round().max(1.0) as usize;
        Self {
            buffer: vec![0.0; len],
            at: 0,
            gain,
        }
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let delayed = self.buffer[self.at];
        let w = flush(x + self.gain * delayed);
        self.buffer[self.at] = w;
        self.at += 1;
        if self.at == self.buffer.len() {
            self.at = 0;
        }
        delayed - self.gain * w
    }
}

/// One of the network's lines.
#[derive(Clone, Debug)]
struct Line {
    /// Built for size 1: every length fits.
    buffer: Vec<f32>,
    /// The slot written next.
    at: usize,
    /// The length sounding, samples, and its gain; during a size change, the length faded to
    /// and its gain.
    len: usize,
    gain: f32,
    next_len: usize,
    next_gain: f32,
    /// The damping filter's state.
    low: f32,
}

impl Line {
    fn new(capacity: usize) -> Self {
        Self {
            buffer: vec![0.0; capacity],
            at: 0,
            len: capacity,
            gain: 0.0,
            next_len: capacity,
            next_gain: 0.0,
            low: 0.0,
        }
    }

    /// What went in `len` samples ago (1 … the buffer's length).
    #[inline]
    fn read(&self, len: usize) -> f32 {
        let i = if self.at >= len {
            self.at - len
        } else {
            self.at + self.buffer.len() - len
        };
        self.buffer[i]
    }

    #[inline]
    fn push(&mut self, x: f32) {
        self.buffer[self.at] = x;
        self.at += 1;
        if self.at == self.buffer.len() {
            self.at = 0;
        }
    }
}

/// Everything sized by the rate: the pre-delay, the diffusers and the lines (built for size 1).
fn buffers(rate: f32) -> (Vec<f32>, [Diffuser; 4], [Line; LINES]) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let predelay = vec![0.0; (MAX_PREDELAY_MS * rate / 1000.0).ceil() as usize + 2];
    let diffusers = std::array::from_fn(|i| Diffuser::new(DIFFUSER_MS[i], DIFFUSER_GAIN[i], rate));
    let longest = lengths(1.0, rate);
    let lines = std::array::from_fn(|i| Line::new(longest[i]));
    (predelay, diffusers, lines)
}

/// The reverb return. See the module's doc.
#[derive(Clone, Debug)]
pub struct Reverb {
    rate: f32,
    settings: ReverbSettings,
    predelay: Vec<f32>,
    /// The slot the pre-delay writes next.
    predelay_at: usize,
    predelay_samples: Glide,
    diffusers: [Diffuser; 4],
    lines: [Line; LINES],
    /// The lengths the size asks for; `resized` when they may differ from the ones sounding.
    target_lengths: [usize; LINES],
    resized: bool,
    /// Samples into a size change's crossfade (0: none), and its length.
    fade_at: usize,
    fade_len: usize,
    decay_s: Glide,
    damping_hz: Glide,
    width: Glide,
    /// The decay and damping the gains and the pole were last computed at.
    designed: (f32, f32),
    pole: f32,
    in_signs: [f32; LINES],
    out_signs: [f32; LINES],
    /// The output's mean square, for [`Reverb::tail_db`], and its coefficient.
    mean_square: f32,
    tail_coefficient: f32,
    /// Samples since the last redesign check, counted across blocks.
    tick: usize,
}

impl Reverb {
    /// Built at `sample_rate` with the default settings; allocates every line for size 1. The
    /// `seed` chooses the network's signs. Every block length is taken (`max_block` is not
    /// needed).
    pub fn new(sample_rate: f32, _max_block: usize, seed: u64) -> Self {
        let rate = sample_rate.max(1.0);
        let settings = ReverbSettings::default();
        let mut rng = Rng::new(seed);
        let in_signs = shuffled_signs(&mut rng);
        let out_signs = shuffled_signs(&mut rng);
        let (predelay, diffusers, lines) = buffers(rate);
        let mut reverb = Self {
            rate,
            settings,
            predelay,
            predelay_at: 0,
            predelay_samples: Glide::new(predelay_samples(settings.predelay_ms, rate), rate),
            diffusers,
            lines,
            target_lengths: lengths(settings.size, rate),
            resized: false,
            fade_at: 0,
            fade_len: fade_len(rate),
            decay_s: Glide::new(settings.decay_s, rate),
            damping_hz: Glide::new(settings.damping_hz, rate),
            width: Glide::new(settings.width, rate),
            designed: (f32::NAN, f32::NAN),
            pole: 0.0,
            in_signs,
            out_signs,
            mean_square: 0.0,
            tail_coefficient: time_coefficient(TAIL_MS, rate),
            tick: 0,
        };
        reverb.reset();
        reverb
    }

    /// Takes `settings` (held to their ranges): the decay, damping, pre-delay and width glide; a
    /// new size crossfades.
    pub fn set(&mut self, settings: &ReverbSettings) {
        let s = settings.clamped();
        if s.size != self.settings.size {
            self.target_lengths = lengths(s.size, self.rate);
            self.resized = true;
        }
        self.settings = s;
        self.decay_s.set(s.decay_s);
        self.damping_hz.set(s.damping_hz);
        self.width.set(s.width);
        self.predelay_samples
            .set(predelay_samples(s.predelay_ms, self.rate));
    }

    /// The output's short-term level (a 100 ms mean square of both sides), dBFS; silence is
    /// [`FLOOR_DB`].
    pub fn tail_db(&self) -> f32 {
        if self.mean_square <= 0.0 {
            FLOOR_DB
        } else {
            (10.0 * self.mean_square.log10()).max(FLOOR_DB)
        }
    }

    /// The gains and the damping pole recomputed if the decay or damping moved since.
    fn design(&mut self) {
        let now = (self.decay_s.value(), self.damping_hz.value());
        if now == self.designed {
            return;
        }
        self.designed = now;
        for line in &mut self.lines {
            line.gain = line_gain(line.len, now.0, self.rate);
            line.next_gain = line_gain(line.next_len, now.0, self.rate);
        }
        self.pole = damping_pole(now.1, self.rate);
    }

    /// A size change's crossfade begun, if the size asks for other lengths.
    fn start_fade(&mut self) {
        self.resized = false;
        if self
            .lines
            .iter()
            .zip(&self.target_lengths)
            .all(|(line, &len)| line.len == len)
        {
            return;
        }
        let decay_s = self.decay_s.value();
        for (line, &len) in self.lines.iter_mut().zip(&self.target_lengths) {
            line.next_len = len;
            line.next_gain = line_gain(len, decay_s, self.rate);
        }
        self.fade_at = 1;
    }

    /// `x` through the pre-delay.
    #[inline]
    fn predelayed(&mut self, x: f32) -> f32 {
        self.predelay[self.predelay_at] = flush(x);
        let out = tap(
            &self.predelay,
            self.predelay_at,
            self.predelay_samples.next(),
        );
        self.predelay_at += 1;
        if self.predelay_at == self.predelay.len() {
            self.predelay_at = 0;
        }
        out
    }

    /// One sample of the network: `x` in, the left and right outputs out.
    #[inline]
    fn network(&mut self, x: f32) -> (f32, f32) {
        if self.fade_at == 0 && self.resized {
            self.start_fade();
        }
        let fading = self.fade_at > 0;
        #[allow(clippy::cast_precision_loss)]
        let c = self.fade_at as f32 / self.fade_len as f32;
        let pole = self.pole;
        let mut outs = [0.0f32; LINES];
        let mut sum = 0.0;
        for (out, line) in outs.iter_mut().zip(self.lines.iter_mut()) {
            let now = line.read(line.len) * line.gain;
            let y = if fading {
                now + (line.read(line.next_len) * line.next_gain - now) * c
            } else {
                now
            };
            line.low = flush(y + (line.low - y) * pole);
            *out = line.low;
            sum += line.low;
        }
        if fading {
            if self.fade_at == self.fade_len {
                for line in &mut self.lines {
                    line.len = line.next_len;
                    line.gain = line.next_gain;
                }
                self.fade_at = 0;
            } else {
                self.fade_at += 1;
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let spread = sum * (2.0 / LINES as f32);
        let (mut left, mut right) = (0.0, 0.0);
        for (i, line) in self.lines.iter_mut().enumerate() {
            let y = outs[i];
            line.push(flush(y - spread + self.in_signs[i] * IN_GAIN * x));
            if i % 2 == 0 {
                left += self.out_signs[i] * y;
            } else {
                right += self.out_signs[i] * y;
            }
        }
        (left * OUT_GAIN, right * OUT_GAIN)
    }
}

impl Processor for Reverb {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.rate = sample_rate.max(1.0);
        let (predelay, diffusers, lines) = buffers(self.rate);
        self.predelay = predelay;
        self.diffusers = diffusers;
        self.lines = lines;
        self.target_lengths = lengths(self.settings.size, self.rate);
        self.fade_len = fade_len(self.rate);
        self.tail_coefficient = time_coefficient(TAIL_MS, self.rate);
        for glide in [
            &mut self.predelay_samples,
            &mut self.decay_s,
            &mut self.damping_hz,
            &mut self.width,
        ] {
            glide.set_sample_rate(self.rate);
        }
        self.predelay_samples
            .set(predelay_samples(self.settings.predelay_ms, self.rate));
        self.reset();
    }

    /// Every sound forgotten; the glides and a pending size land where they are set.
    fn reset(&mut self) {
        self.predelay.fill(0.0);
        self.predelay_at = 0;
        for diffuser in &mut self.diffusers {
            diffuser.buffer.fill(0.0);
            diffuser.at = 0;
        }
        for (line, &len) in self.lines.iter_mut().zip(&self.target_lengths) {
            line.buffer.fill(0.0);
            line.at = 0;
            line.len = len;
            line.next_len = len;
            line.low = 0.0;
        }
        self.resized = false;
        self.fade_at = 0;
        for glide in [
            &mut self.predelay_samples,
            &mut self.decay_s,
            &mut self.damping_hz,
            &mut self.width,
        ] {
            glide.jump(glide.target());
        }
        self.mean_square = 0.0;
        self.tick = 0;
        self.designed = (f32::NAN, f32::NAN);
        self.design();
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if self.tick == 0 {
                self.design();
            }
            self.tick = (self.tick + 1) % REDESIGN_EVERY;
            self.decay_s.next();
            self.damping_hz.next();

            let x = self.predelayed(0.5 * (*l + *r));
            let x = self.diffusers.iter_mut().fold(x, |x, d| d.run(x));
            let (wet_l, wet_r) = self.network(x);
            let width = self.width.next();
            let (same, cross) = (0.5 * (1.0 + width), 0.5 * (1.0 - width));
            *l = wet_l * same + wet_r * cross;
            *r = wet_r * same + wet_l * cross;
            let power = 0.5 * (*l * *l + *r * *r);
            self.mean_square = flush(power + (self.mean_square - power) * self.tail_coefficient);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    /// A reverb at `settings`, landed (no glide, no fade).
    fn built(settings: &ReverbSettings, seed: u64, rate: f32) -> Reverb {
        let mut r = Reverb::new(rate, 512, seed);
        r.set(settings);
        r.reset();
        r
    }

    /// `left` and `right` through it in blocks of 512.
    fn run(r: &mut Reverb, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let (mut l, mut rr) = (left.to_vec(), right.to_vec());
        for (bl, br) in l.chunks_mut(512).zip(rr.chunks_mut(512)) {
            r.process(bl, br);
        }
        (l, rr)
    }

    /// The response to a unit impulse on both sides, `seconds` long.
    fn impulse_response(
        settings: &ReverbSettings,
        seconds: f32,
        rate: f32,
    ) -> (Vec<f32>, Vec<f32>) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let mut x = vec![0.0; (seconds * rate) as usize];
        x[0] = 1.0;
        run(&mut built(settings, 1, rate), &x, &x)
    }

    /// The RT60 by Schroeder's backward integration of both sides' energy: a straight line fitted
    /// (least squares) to the decay curve from −5 to −35 dB, its 30 dB doubled.
    fn schroeder_rt60(left: &[f32], right: &[f32], rate: f32) -> f64 {
        let mut curve: Vec<f64> = left
            .iter()
            .zip(right)
            .map(|(&l, &r)| f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r))
            .collect();
        let mut acc = 0.0;
        for e in curve.iter_mut().rev() {
            acc += *e;
            *e = acc;
        }
        let total = curve[0];
        let (mut n, mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (i, &e) in curve.iter().enumerate() {
            let db = 10.0 * (e / total).log10();
            if (-35.0..=-5.0).contains(&db) {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f64 / f64::from(rate);
                n += 1.0;
                sx += t;
                sy += db;
                sxx += t * t;
                sxy += t * db;
            }
        }
        let slope = (n * sxy - sx * sy) / (n * sxx - sx * sx);
        -60.0 / slope
    }

    fn first_above_minus_80_db(l: &[f32], r: &[f32]) -> usize {
        let floor = 1e-4;
        l.iter()
            .zip(r)
            .position(|(a, b)| a.abs() > floor || b.abs() > floor)
            .unwrap_or(usize::MAX)
    }

    #[test]
    fn the_measured_rt60_is_the_decay_set_with_damping_off() {
        for decay_s in [1.0f32, 4.0] {
            let s = ReverbSettings {
                decay_s,
                damping_hz: 20_000.0,
                ..ReverbSettings::default()
            };
            let (l, r) = impulse_response(&s, 2.0 * decay_s + 0.5, RATE);
            let rt60 = schroeder_rt60(&l, &r, RATE);
            let error = (rt60 / f64::from(decay_s) - 1.0).abs();
            assert!(error < 0.1, "decay {decay_s} s measured {rt60} s");
        }
    }

    #[test]
    fn damping_shortens_the_broadband_decay() {
        // Honest about what `decay_s` means: with damping on, the highs (and a little of the
        // mids) die sooner, so the whole band reads shorter — though not by much, the late
        // decay being the lows' (about 0.92 of it at 2 kHz, simulated).
        let off = ReverbSettings {
            decay_s: 1.0,
            damping_hz: 20_000.0,
            ..ReverbSettings::default()
        };
        let on = ReverbSettings {
            damping_hz: 2_000.0,
            ..off
        };
        let (l, r) = impulse_response(&off, 2.5, RATE);
        let undamped = schroeder_rt60(&l, &r, RATE);
        let (l, r) = impulse_response(&on, 2.5, RATE);
        let damped = schroeder_rt60(&l, &r, RATE);
        assert!(damped < 0.96 * undamped, "{damped} s against {undamped} s");
    }

    #[test]
    fn nothing_comes_back_before_the_predelay() {
        let at = |predelay_ms| {
            let s = ReverbSettings {
                predelay_ms,
                ..ReverbSettings::default()
            };
            let (l, r) = impulse_response(&s, 0.5, RATE);
            first_above_minus_80_db(&l, &r)
        };
        let (none, twenty, hundred) = (at(0.0), at(20.0), at(100.0));
        assert!(twenty >= 960, "{twenty}");
        assert!(hundred >= 4800, "{hundred}");
        // The pre-delay moves the whole response by exactly its length.
        assert_eq!(twenty - none, 960);
        assert_eq!(hundred - none, 4800);
        // And the network answers within its shortest line (26 ms at size ½).
        assert!(none < 1_300, "{none}");
    }

    #[test]
    fn the_same_seed_gives_the_same_bits() {
        let mut noise = Rng::new(3);
        let x: Vec<f32> = (0..24_000)
            .map(|i| {
                if i < 4_800 {
                    noise.next_bipolar() * 0.5
                } else {
                    0.0
                }
            })
            .collect();
        let s = ReverbSettings::default();
        let a = run(&mut built(&s, 9, RATE), &x, &x);
        let b = run(&mut built(&s, 9, RATE), &x, &x);
        assert_eq!(a, b);
        let other = run(&mut built(&s, 10, RATE), &x, &x);
        assert_ne!(a, other);
    }

    #[test]
    fn width_zero_makes_both_sides_the_same() {
        let mut noise = Rng::new(5);
        let left: Vec<f32> = (0..24_000)
            .map(|i| if i < 4_800 { noise.next_bipolar() } else { 0.0 })
            .collect();
        let silent = vec![0.0; left.len()];
        let s = ReverbSettings {
            width: 0.0,
            ..ReverbSettings::default()
        };
        let (l, r) = run(&mut built(&s, 1, RATE), &left, &silent);
        assert!(l.iter().any(|&x| x != 0.0));
        assert_eq!(l, r);
        // At full width they differ: the sides come from different lines.
        let wide = run(
            &mut built(&ReverbSettings::default(), 1, RATE),
            &left,
            &silent,
        );
        assert_ne!(wide.0, wide.1);
    }

    #[test]
    fn a_minute_of_silence_after_an_impulse_dies_to_exact_zero() {
        // At 16 kHz to keep the minute quick; nothing here depends on the rate.
        let rate = 16_000.0;
        let (l, r) = impulse_response(&ReverbSettings::default(), 61.0, rate);
        assert!(l
            .iter()
            .chain(&r)
            .all(|&s| s.is_finite() && (s == 0.0 || s.is_normal())));
        let last_second = l.len() - 16_000;
        assert!(l[last_second..].iter().all(|&s| s == 0.0));
        assert!(r[last_second..].iter().all(|&s| s == 0.0));
    }

    #[test]
    fn the_tail_reading_follows_the_sound() {
        let mut reverb = built(&ReverbSettings::default(), 1, RATE);
        assert_eq!(reverb.tail_db(), FLOOR_DB);
        let mut x = vec![0.0; 9_600];
        x[0] = 1.0;
        run(&mut reverb, &x, &x);
        let loud = reverb.tail_db();
        assert!(loud > -60.0 && loud < 0.0, "{loud}");
        let quiet = vec![0.0; 48_000];
        run(&mut reverb, &quiet, &quiet);
        // A second later, 2 s of decay: about 30 dB down.
        let later = reverb.tail_db();
        assert!(
            later < loud - 20.0 && later > loud - 45.0,
            "{loud} then {later}"
        );
    }

    #[test]
    fn the_cards_envelope_falls_sixty_db_in_the_decay_after_the_predelay() {
        let s = ReverbSettings::default();
        assert_eq!(decay_db(&s, 0.0), FLOOR_DB);
        assert_eq!(decay_db(&s, 0.019), FLOOR_DB);
        assert_eq!(decay_db(&s, 0.02), 0.0);
        assert!((decay_db(&s, 2.02) + 60.0).abs() < 1e-3);
        assert!((decay_db(&s, 1.02) + 30.0).abs() < 1e-3);
        assert_eq!(decay_db(&s, 100.0), FLOOR_DB);
        assert_eq!(decay_db(&s, f32::NAN), FLOOR_DB);
    }

    #[test]
    fn settings_are_held_to_their_ranges() {
        let wild = ReverbSettings {
            size: 7.0,
            decay_s: 0.0,
            predelay_ms: f32::INFINITY,
            damping_hz: 1e9,
            width: -1.0,
        }
        .clamped();
        assert_eq!(
            wild,
            ReverbSettings {
                size: 1.0,
                decay_s: 0.2,
                predelay_ms: 20.0,
                damping_hz: 20_000.0,
                width: 0.0,
            }
        );
    }

    #[test]
    fn the_lines_are_different_primes_that_fit_their_buffers() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let longest = lengths(1.0, rate);
            for size in [0.0, 0.25, 0.5, 1.0] {
                let lens = lengths(size, rate);
                for (i, &len) in lens.iter().enumerate() {
                    assert!(is_prime(len), "{len}");
                    assert!(len <= longest[i]);
                    assert!(i == 0 || len > lens[i - 1]);
                }
            }
        }
    }

    #[test]
    fn a_size_change_crossfades_without_a_click() {
        // A steady 100 Hz sine through a short reverb, the size changed halfway: the output's
        // largest step from one sample to the next stays what the steady sound's is.
        let sine: Vec<f32> = (0..96_000)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f32 / RATE;
                0.25 * (std::f32::consts::TAU * 100.0 * t).sin()
            })
            .collect();
        let short = ReverbSettings {
            decay_s: 0.5,
            predelay_ms: 0.0,
            ..ReverbSettings::default()
        };
        let mut reverb = built(&short, 1, RATE);
        let (before, _) = run(&mut reverb, &sine[..48_000], &sine[..48_000]);
        reverb.set(&ReverbSettings { size: 0.9, ..short });
        let (after, _) = run(&mut reverb, &sine[48_000..], &sine[48_000..]);
        let step = |x: &[f32]| {
            x.windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f32::max)
        };
        let steady = step(&before[24_000..]).max(step(&after[24_000..]));
        let change = step(&after[..4_800]);
        assert!(change < 1.5 * steady, "{change} against {steady}");
    }

    #[test]
    fn any_block_length_gives_the_same_bits_and_none_is_refused() {
        let mut noise = Rng::new(8);
        let x: Vec<f32> = (0..9_000).map(|_| noise.next_bipolar()).collect();
        let s = ReverbSettings::default();
        let mut whole = built(&s, 2, RATE);
        let (mut l, mut r) = (x.clone(), x.clone());
        whole.process(&mut l, &mut r);
        let mut pieces = built(&s, 2, RATE);
        let (mut l2, mut r2) = (x.clone(), x);
        let mut at = 0;
        for len in [0, 1, 7, 31, 32, 33, 1000, 4096].iter().cycle() {
            let end = (at + len).min(l2.len());
            pieces.process(&mut l2[at..end], &mut r2[at..end]);
            at = end;
            if at == l2.len() {
                break;
            }
        }
        assert_eq!(l, l2);
        assert_eq!(r, r2);
    }
}
