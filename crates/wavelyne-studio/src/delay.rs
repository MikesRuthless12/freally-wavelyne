//! The delay return (TASK-402, FR-177): what comes back from every strip's delay send, 100 %
//! wet. A return carries no dry sound, so there is no mix knob.
//!
//! **The algorithm.** Two circular buffers (left, right), each [`MAX_SECONDS`] long, are written
//! with the input plus the echo fed back. The echo is read `time` samples back (linear
//! interpolation between samples, exact when the time is a whole number of samples), then runs
//! through a low cut (a 12 dB/octave high-pass) and a high cut (a 12 dB/octave low-pass), both
//! Butterworth biquads ([`crate::biquad`]). What leaves the filters is both the return's output
//! and, times `feedback`, what is written back: the filters sit **inside the loop**, so every
//! echo, the first included, has passed them once more than the one before, and the repeats grow
//! darker and thinner.
//!
//! - **The time.** Synced (the default): `division × feel` at the song's tempo
//!   ([`Delay::set_tempo`]); a quarter at 120 BPM is 500 ms, dotted is × 1.5, triplet × 2/3.
//!   Free: `ms`. Either way it is held to [`MAX_SECONDS`].
//! - **Ping-pong.** The input summed to mono (`(left + right) / 2`) is written into the left line
//!   only; the left echo feeds the right line and the right echo the left. So the first echo is
//!   heard on the left, the next on the right, and so on, one `time` apart.
//! - **A time change crossfades.** A second read head starts at the new time and the output fades
//!   from the old head to the new over 30 ms (linear gains summing to one): the time jumps with
//!   no click and no pitch bend. A change made during a fade waits for it to end.
//! - **Glides.** The feedback glides (≈ 30 ms); the cut-offs glide, the filters redesigned every
//!   32 samples while they move (counted across blocks, so any block lengths give the same bits).
//!   Ping-pong is taken at a block's edge.
//!
//! **Settings** ([`DelaySettings`]): synced or not, division (sixteenth … half), feel (straight,
//! dotted, triplet), `ms` 1 … 2000, feedback 0 … 0.95, low cut 20 … 2000 Hz, high cut
//! 1000 … 20 000 Hz. The tempo is held to 20 … 999 BPM.
//!
//! **Bypass:** none — the return is the effect; a send at −∞ is its bypass.
//!
//! **Latency:** none. The echo's time is the effect, not a delay the mixer compensates.

use crate::biquad::{Design, Shape, Stereo};
use crate::util::{flush, gain_to_db, held, Glide, FLOOR_DB, GLIDE_MS};
use crate::Processor;

/// The longest echo, seconds: the buffers' length. A longer time is held to it.
pub const MAX_SECONDS: f32 = 4.0;

/// The tempo's range, BPM (the song's own), and what a tempo that is not a number reads as.
const BPM_MIN: f64 = 20.0;
const BPM_MAX: f64 = 999.0;
const BPM_DEFAULT: f64 = 120.0;

/// How often (samples) gliding cut-offs redesign the filters.
const REDESIGN_EVERY: usize = 32;

/// The cut filters' Q: Butterworth, no bump at the corner, so the loop never gains.
const CUT_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// A synced echo's note value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub enum DelayDivision {
    /// A sixteenth note.
    Sixteenth,
    /// An eighth note.
    Eighth,
    /// A quarter note: one beat.
    #[default]
    Quarter,
    /// A half note.
    Half,
}

impl DelayDivision {
    /// Its length in quarter notes.
    fn quarters(self) -> f64 {
        match self {
            Self::Sixteenth => 0.25,
            Self::Eighth => 0.5,
            Self::Quarter => 1.0,
            Self::Half => 2.0,
        }
    }
}

/// A synced echo's feel: the note value as written, dotted (× 1.5) or a triplet (× 2/3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub enum DelayFeel {
    /// The note value as written.
    #[default]
    Straight,
    /// Dotted: half as long again.
    Dotted,
    /// A triplet: two thirds as long.
    Triplet,
}

impl DelayFeel {
    fn factor(self) -> f64 {
        match self {
            Self::Straight => 1.0,
            Self::Dotted => 1.5,
            Self::Triplet => 2.0 / 3.0,
        }
    }
}

/// The delay return's card.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct DelaySettings {
    /// On the song's beat (`division × feel` at its tempo); off, `ms`.
    pub sync: bool,
    /// The note value when synced.
    pub division: DelayDivision,
    /// The note value's feel when synced.
    pub feel: DelayFeel,
    /// The free time, ms (1 … 2000), when not synced.
    pub ms: f32,
    /// How much of each echo comes back as the next (0 … 0.95).
    pub feedback: f32,
    /// The first echo on the left, the next on the right, alternating.
    pub ping_pong: bool,
    /// The low cut (high-pass) in the loop, Hz (20 … 2000).
    pub low_cut_hz: f32,
    /// The high cut (low-pass) in the loop, Hz (1000 … 20 000).
    pub high_cut_hz: f32,
}

impl Default for DelaySettings {
    fn default() -> Self {
        Self {
            sync: true,
            division: DelayDivision::Quarter,
            feel: DelayFeel::Straight,
            ms: 250.0,
            feedback: 0.35,
            ping_pong: false,
            low_cut_hz: 150.0,
            high_cut_hz: 9000.0,
        }
    }
}

impl DelaySettings {
    /// Every field held to its range; one that is not a finite number is its default.
    pub fn clamped(self) -> Self {
        let d = Self::default();
        Self {
            ms: held(self.ms, 1.0, 2000.0, d.ms),
            feedback: held(self.feedback, 0.0, 0.95, d.feedback),
            low_cut_hz: held(self.low_cut_hz, 20.0, 2000.0, d.low_cut_hz),
            high_cut_hz: held(self.high_cut_hz, 1000.0, 20_000.0, d.high_cut_hz),
            ..self
        }
    }

    /// The echo's time, seconds, at `bpm` (synced) or `ms`, held to [`MAX_SECONDS`]: the one sum
    /// the processor and [`taps`] both make.
    fn seconds(&self, bpm: f64) -> f64 {
        let s = self.clamped();
        let seconds = if s.sync {
            60.0 / tempo(bpm) * s.division.quarters() * s.feel.factor()
        } else {
            f64::from(s.ms) / 1000.0
        };
        seconds.min(f64::from(MAX_SECONDS))
    }
}

/// The song's tempo held to its range; not a number reads as 120 BPM.
fn tempo(bpm: f64) -> f64 {
    if bpm.is_finite() {
        bpm.clamp(BPM_MIN, BPM_MAX)
    } else {
        BPM_DEFAULT
    }
}

/// The first echoes the card draws, written into `out`: each one's time (ms after the sound),
/// level (dB against the sound: `feedback^k` for the k-th repeat, the filters ignored, so a
/// broadband echo is this or quieter) and side (−1 left, 1 right, 0 both; ping-pong starts on the
/// left). Stops when `out` is full or the next echo would be at or below [`FLOOR_DB`]; returns
/// how many it wrote.
pub fn taps(settings: &DelaySettings, bpm: f64, out: &mut [(f32, f32, i8)]) -> usize {
    let s = settings.clamped();
    let ms = s.seconds(bpm) * 1000.0;
    let step_db = f64::from(gain_to_db(s.feedback));
    let mut written = 0;
    for (k, slot) in out.iter_mut().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let k = k as f64;
        let level_db = if k == 0.0 { 0.0 } else { step_db * k };
        if level_db <= f64::from(FLOOR_DB) {
            break;
        }
        let side = match (s.ping_pong, written % 2) {
            (false, _) => 0,
            (true, 0) => -1,
            (true, _) => 1,
        };
        #[allow(clippy::cast_possible_truncation)]
        let tap = (((k + 1.0) * ms) as f32, level_db as f32, side);
        *slot = tap;
        written += 1;
    }
    written
}

/// The sample `delay` samples before slot `at` of a circular `buffer` (not empty), linearly
/// interpolated; exact at a whole number. `delay` runs from 0 to `buffer.len() − 1`.
#[inline]
pub(crate) fn tap(buffer: &[f32], at: usize, delay: f32) -> f32 {
    let len = buffer.len();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = (delay.max(0.0) as usize).min(len - 1);
    #[allow(clippy::cast_precision_loss)]
    let frac = delay - whole as f32;
    let i0 = if at >= whole {
        at - whole
    } else {
        at + len - whole
    };
    let now = buffer[i0];
    if frac > 0.0 {
        let before = buffer[if i0 == 0 { len - 1 } else { i0 - 1 }];
        now + (before - now) * frac
    } else {
        now
    }
}

/// The buffers' length at `rate`: [`MAX_SECONDS`] and room to interpolate.
fn buffer_len(rate: f32) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let len = (MAX_SECONDS * rate).ceil() as usize + 2;
    len
}

/// A time change's crossfade, samples (the glide's 30 ms).
fn fade_len(rate: f32) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let len = (GLIDE_MS * 0.001 * rate).round().max(1.0) as usize;
    len
}

/// The delay return. See the module's doc.
#[derive(Clone, Debug)]
pub struct Delay {
    rate: f32,
    settings: DelaySettings,
    bpm: f64,
    left: Vec<f32>,
    right: Vec<f32>,
    /// The slot written next (the same in both buffers).
    write: usize,
    /// The time the echo is read at, samples; during a change, the time faded to; the time set.
    time: f32,
    next_time: f32,
    target_time: f32,
    /// Samples into a time change's crossfade (0: none), and its length.
    fade_at: usize,
    fade_len: usize,
    feedback: Glide,
    low_cut_hz: Glide,
    high_cut_hz: Glide,
    /// The cut-offs the filters were last designed at.
    designed: (f32, f32),
    low_cut: Stereo,
    high_cut: Stereo,
    /// Samples since the last redesign check, counted across blocks.
    tick: usize,
}

impl Delay {
    /// Built at `sample_rate` with the default settings at 120 BPM; allocates the buffers. Every
    /// block length is taken (`max_block` is not needed).
    pub fn new(sample_rate: f32, _max_block: usize) -> Self {
        let rate = sample_rate.max(1.0);
        let settings = DelaySettings::default();
        let len = buffer_len(rate);
        let mut delay = Self {
            rate,
            settings,
            bpm: BPM_DEFAULT,
            left: vec![0.0; len],
            right: vec![0.0; len],
            write: 0,
            time: 1.0,
            next_time: 1.0,
            target_time: 1.0,
            fade_at: 0,
            fade_len: fade_len(rate),
            feedback: Glide::new(settings.feedback, rate),
            low_cut_hz: Glide::new(settings.low_cut_hz, rate),
            high_cut_hz: Glide::new(settings.high_cut_hz, rate),
            designed: (0.0, 0.0),
            low_cut: Stereo::default(),
            high_cut: Stereo::default(),
            tick: 0,
        };
        delay.target_time = delay.time_samples();
        delay.reset();
        delay
    }

    /// Takes `settings` (held to their ranges): the feedback and the cut-offs glide, a new time
    /// crossfades, ping-pong switches at this block's edge.
    pub fn set(&mut self, settings: &DelaySettings) {
        self.settings = settings.clamped();
        self.feedback.set(self.settings.feedback);
        self.low_cut_hz.set(self.settings.low_cut_hz);
        self.high_cut_hz.set(self.settings.high_cut_hz);
        self.target_time = self.time_samples();
    }

    /// The song's tempo (held to 20 … 999 BPM): a synced time follows it, crossfading.
    pub fn set_tempo(&mut self, bpm: f64) {
        self.bpm = tempo(bpm);
        self.target_time = self.time_samples();
    }

    /// The time the settings ask for, samples, within the buffer.
    fn time_samples(&self) -> f32 {
        #[allow(clippy::cast_possible_truncation)]
        let samples = (self.settings.seconds(self.bpm) * f64::from(self.rate)) as f32;
        #[allow(clippy::cast_precision_loss)]
        let longest = (self.left.len() - 1) as f32;
        samples.min(longest).max(1.0)
    }

    /// The filters redesigned if a cut-off has moved since.
    fn design_filters(&mut self) {
        let hz = (self.low_cut_hz.value(), self.high_cut_hz.value());
        if hz != self.designed {
            self.low_cut.design = Design::new(Shape::HighPass, hz.0, CUT_Q, 0.0, self.rate);
            self.high_cut.design = Design::new(Shape::LowPass, hz.1, CUT_Q, 0.0, self.rate);
            self.designed = hz;
        }
    }

    /// Both lines' echoes now: the old time's head, faded toward the new one's during a change.
    #[inline]
    fn heads(&mut self) -> (f32, f32) {
        if self.fade_at == 0 && self.time != self.target_time {
            self.next_time = self.target_time;
            self.fade_at = 1;
        }
        let old = (
            tap(&self.left, self.write, self.time),
            tap(&self.right, self.write, self.time),
        );
        if self.fade_at == 0 {
            return old;
        }
        let new = (
            tap(&self.left, self.write, self.next_time),
            tap(&self.right, self.write, self.next_time),
        );
        #[allow(clippy::cast_precision_loss)]
        let c = self.fade_at as f32 / self.fade_len as f32;
        if self.fade_at == self.fade_len {
            self.time = self.next_time;
            self.fade_at = 0;
        } else {
            self.fade_at += 1;
        }
        (old.0 + (new.0 - old.0) * c, old.1 + (new.1 - old.1) * c)
    }
}

impl Processor for Delay {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.rate = sample_rate.max(1.0);
        let len = buffer_len(self.rate);
        self.left = vec![0.0; len];
        self.right = vec![0.0; len];
        self.fade_len = fade_len(self.rate);
        for glide in [
            &mut self.feedback,
            &mut self.low_cut_hz,
            &mut self.high_cut_hz,
        ] {
            glide.set_sample_rate(self.rate);
        }
        self.designed = (0.0, 0.0);
        self.target_time = self.time_samples();
        self.reset();
    }

    /// Every echo forgotten; the glides and a pending time land where they are set.
    fn reset(&mut self) {
        self.left.fill(0.0);
        self.right.fill(0.0);
        self.write = 0;
        self.time = self.target_time;
        self.next_time = self.target_time;
        self.fade_at = 0;
        for glide in [
            &mut self.feedback,
            &mut self.low_cut_hz,
            &mut self.high_cut_hz,
        ] {
            glide.jump(glide.target());
        }
        self.low_cut.reset();
        self.high_cut.reset();
        self.tick = 0;
        self.design_filters();
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let ping_pong = self.settings.ping_pong;
        let len = self.left.len();
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if self.tick == 0 {
                self.design_filters();
            }
            self.tick = (self.tick + 1) % REDESIGN_EVERY;
            self.low_cut_hz.next();
            self.high_cut_hz.next();
            let feedback = self.feedback.next();

            let (echo_l, echo_r) = self.heads();
            let (echo_l, echo_r) = self.low_cut.run(echo_l, echo_r);
            let (echo_l, echo_r) = self.high_cut.run(echo_l, echo_r);
            let (echo_l, echo_r) = (flush(echo_l), flush(echo_r));
            let (into_l, into_r) = if ping_pong {
                (0.5 * (*l + *r) + feedback * echo_r, feedback * echo_l)
            } else {
                (*l + feedback * echo_l, *r + feedback * echo_r)
            };
            self.left[self.write] = flush(into_l);
            self.right[self.write] = flush(into_r);
            self.write += 1;
            if self.write == len {
                self.write = 0;
            }
            *l = echo_l;
            *r = echo_r;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;
    /// A quarter note at 120 BPM, samples at 48 kHz.
    const QUARTER: usize = 24_000;

    /// The cut filters wide open: 20 Hz and 20 kHz.
    fn wide(settings: DelaySettings) -> DelaySettings {
        DelaySettings {
            low_cut_hz: 20.0,
            high_cut_hz: 20_000.0,
            ..settings
        }
    }

    /// A delay at `settings` and 120 BPM, landed (no glide, no fade).
    fn built(settings: &DelaySettings) -> Delay {
        let mut d = Delay::new(RATE, 512);
        d.set(settings);
        d.set_tempo(120.0);
        d.reset();
        d
    }

    /// `left` and `right` through it in blocks of 512.
    fn run(d: &mut Delay, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let (mut l, mut r) = (left.to_vec(), right.to_vec());
        for (bl, br) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
            d.process(bl, br);
        }
        (l, r)
    }

    fn impulse(len: usize) -> Vec<f32> {
        let mut x = vec![0.0; len];
        x[0] = 1.0;
        x
    }

    /// A 10 ms Hann-windowed 1 kHz burst (ten whole cycles) at the start of `len` samples: its
    /// spectrum sits well inside the wide-open filters' passband.
    fn burst(len: usize) -> Vec<f32> {
        let mut x = vec![0.0; len];
        for (i, s) in x.iter_mut().take(480).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f32;
            let window = 0.5 - 0.5 * (std::f32::consts::TAU * t / 480.0).cos();
            *s = window * (std::f32::consts::TAU * 1_000.0 * t / RATE).sin();
        }
        x
    }

    fn energy(x: &[f32]) -> f64 {
        x.iter().map(|&s| f64::from(s) * f64::from(s)).sum()
    }

    fn first_sound(x: &[f32]) -> Option<usize> {
        x.iter().position(|&s| s != 0.0)
    }

    fn loudest(x: &[f32]) -> usize {
        let mut at = 0;
        for (i, s) in x.iter().enumerate() {
            if s.abs() > x[at].abs() {
                at = i;
            }
        }
        at
    }

    #[test]
    fn a_quarter_at_120_bpm_echoes_exactly_24_000_samples_later() {
        let mut d = built(&wide(DelaySettings {
            feedback: 0.0,
            ..DelaySettings::default()
        }));
        let x = impulse(30_000);
        let (l, r) = run(&mut d, &x, &x);
        // Nothing before the echo, and its peak on the very sample (the wide filters' impulse
        // response is largest at its first sample).
        assert_eq!(first_sound(&l), Some(QUARTER));
        assert_eq!(loudest(&l), QUARTER);
        assert_eq!(l, r);
    }

    #[test]
    fn the_first_echo_comes_back_at_the_level_it_went_in() {
        let mut d = built(&wide(DelaySettings {
            feedback: 0.0,
            ..DelaySettings::default()
        }));
        let x = burst(30_000);
        let (l, _) = run(&mut d, &x, &x);
        let went_in = energy(&x[..2_000]);
        let came_back = energy(&l[QUARTER..QUARTER + 2_000]);
        let db = 10.0 * (came_back / went_in).log10();
        assert!(db.abs() < 0.05, "{db} dB");
    }

    #[test]
    fn a_feedback_of_one_half_brings_the_next_echo_back_six_db_down() {
        let mut d = built(&wide(DelaySettings {
            feedback: 0.5,
            ..DelaySettings::default()
        }));
        let x = burst(3 * QUARTER);
        let (l, _) = run(&mut d, &x, &x);
        let first = energy(&l[QUARTER..QUARTER + 2_000]);
        let second = energy(&l[2 * QUARTER..2 * QUARTER + 2_000]);
        let db = 10.0 * (second / first).log10();
        assert!((db + 6.02).abs() < 0.5, "{db} dB");
    }

    #[test]
    fn the_divisions_and_feels_are_their_note_values() {
        use DelayDivision::{Eighth, Half, Quarter, Sixteenth};
        use DelayFeel::{Dotted, Straight, Triplet};
        // A dotted eighth is ¾ of a quarter, a triplet quarter ⅔.
        for (division, feel, samples) in [
            (Eighth, Dotted, 18_000),
            (Quarter, Triplet, 16_000),
            (Sixteenth, Straight, 6_000),
            (Half, Straight, 48_000),
        ] {
            let mut d = built(&DelaySettings {
                division,
                feel,
                feedback: 0.0,
                ..DelaySettings::default()
            });
            let x = impulse(50_000);
            let (l, _) = run(&mut d, &x, &x);
            assert_eq!(first_sound(&l), Some(samples), "{division:?} {feel:?}");
        }
    }

    #[test]
    fn the_tempo_and_the_free_time_set_the_echo() {
        let quiet = DelaySettings {
            feedback: 0.0,
            ..DelaySettings::default()
        };
        let mut d = built(&quiet);
        d.set_tempo(90.0);
        d.reset();
        let x = impulse(40_000);
        assert_eq!(first_sound(&run(&mut d, &x, &x).0), Some(32_000));

        let mut d = built(&DelaySettings {
            sync: false,
            ms: 250.0,
            ..quiet
        });
        assert_eq!(first_sound(&run(&mut d, &x, &x).0), Some(12_000));

        // A dotted half at 20 BPM is 9 s, held to the buffer's 4.
        let mut d = built(&DelaySettings {
            division: DelayDivision::Half,
            feel: DelayFeel::Dotted,
            ..quiet
        });
        d.set_tempo(20.0);
        d.reset();
        let x = impulse(200_000);
        assert_eq!(first_sound(&run(&mut d, &x, &x).0), Some(192_000));
    }

    #[test]
    fn ping_pong_starts_on_the_left_and_alternates() {
        let mut d = built(&wide(DelaySettings {
            feedback: 0.5,
            ping_pong: true,
            ..DelaySettings::default()
        }));
        // Left only: the mono sum still reaches the left line first.
        let x = impulse(4 * QUARTER + 2_000);
        let silent = vec![0.0; x.len()];
        let (l, r) = run(&mut d, &x, &silent);
        for k in 1..=4 {
            let at = k * QUARTER..k * QUARTER + 2_000;
            let (el, er) = (energy(&l[at.clone()]), energy(&r[at]));
            let (heard, other) = if k % 2 == 1 { (el, er) } else { (er, el) };
            assert!(heard > 1e-4, "echo {k}: {heard}");
            assert!(other < heard * 1e-12, "echo {k}: {other} on the other side");
        }
    }

    #[test]
    fn silence_in_is_silence_out_and_a_long_tail_dies_to_exact_zero() {
        let mut d = built(&DelaySettings::default());
        let zeros = vec![0.0; 48_000];
        let (l, r) = run(&mut d, &zeros, &zeros);
        assert!(l.iter().chain(&r).all(|&s| s == 0.0));

        // 10 ms and the most feedback: three thousand echoes in 30 s.
        let mut d = built(&DelaySettings {
            sync: false,
            ms: 10.0,
            feedback: 0.95,
            ..DelaySettings::default()
        });
        let x = impulse(30 * 48_000);
        let (l, r) = run(&mut d, &x, &x);
        assert!(l
            .iter()
            .chain(&r)
            .all(|&s| s.is_finite() && (s == 0.0 || s.is_normal())));
        assert!(l[29 * 48_000..].iter().all(|&s| s == 0.0));
        assert!(r[29 * 48_000..].iter().all(|&s| s == 0.0));
    }

    #[test]
    fn a_new_time_crossfades_without_a_click() {
        let at = |ms| {
            wide(DelaySettings {
                sync: false,
                ms,
                feedback: 0.0,
                ..DelaySettings::default()
            })
        };
        let sine: Vec<f32> = (0..96_000)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f32 / RATE;
                (std::f32::consts::TAU * 200.0 * t).sin()
            })
            .collect();
        let mut d = built(&at(100.0));
        let (mut l, mut r) = run(&mut d, &sine[..48_000], &sine[..48_000]);
        // 202.5 ms later is 40½ cycles: the new head reads the sine upside down.
        d.set(&at(302.5));
        let (l2, r2) = run(&mut d, &sine[48_000..], &sine[48_000..]);
        l.extend(l2);
        r.extend(r2);
        // A 200 Hz sine moves at most 0.026 a sample; a jump between the heads would be ~1.
        let step = l
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(step < 0.04, "{step}");
        // And the new time took: the same as a delay built at 302.5 ms.
        let mut fresh = built(&at(302.5));
        let (want, _) = run(&mut fresh, &sine, &sine);
        for i in 95_000..96_000 {
            assert!((l[i] - want[i]).abs() < 1e-4, "{i}");
        }
        assert_eq!(l, r);
    }

    #[test]
    fn the_cards_taps_are_the_echoes_heard() {
        let mut out = [(0.0, 0.0, 0); 4];
        let s = DelaySettings {
            feedback: 0.5,
            ping_pong: true,
            ..DelaySettings::default()
        };
        assert_eq!(taps(&s, 120.0, &mut out), 4);
        assert_eq!(out[0], (500.0, 0.0, -1));
        for (k, &(ms, db, side)) in out.iter().enumerate().skip(1) {
            #[allow(clippy::cast_precision_loss)]
            let k = k as f32;
            assert!((ms - 500.0 * (k + 1.0)).abs() < 1e-3);
            assert!((db + 6.0206 * k).abs() < 1e-3, "{db}");
            assert_eq!(side, if k as usize % 2 == 1 { 1 } else { -1 });
        }
        // No feedback: one echo. Not ping-pong: both sides.
        let none = DelaySettings {
            feedback: 0.0,
            ..DelaySettings::default()
        };
        assert_eq!(taps(&none, 120.0, &mut out), 1);
        assert_eq!(out[0], (500.0, 0.0, 0));
        assert_eq!(taps(&s, 120.0, &mut []), 0);
    }

    #[test]
    fn settings_are_held_to_their_ranges() {
        let wild = DelaySettings {
            ms: 9e9,
            feedback: 2.0,
            low_cut_hz: f32::NAN,
            high_cut_hz: -1.0,
            ..DelaySettings::default()
        }
        .clamped();
        assert_eq!(wild.ms, 2000.0);
        assert_eq!(wild.feedback, 0.95);
        assert_eq!(wild.low_cut_hz, 150.0);
        assert_eq!(wild.high_cut_hz, 1000.0);
        // A tempo that is not a number reads as 120 BPM.
        let mut out = [(0.0, 0.0, 0); 1];
        taps(&DelaySettings::default(), f64::NAN, &mut out);
        assert_eq!(out[0].0, 500.0);
    }

    #[test]
    fn any_block_length_gives_the_same_bits_and_none_is_refused() {
        let s = DelaySettings {
            sync: false,
            ms: 3.3,
            feedback: 0.8,
            ping_pong: true,
            ..DelaySettings::default()
        };
        let x = burst(9_000);
        let mut whole = built(&s);
        let (mut l, mut r) = (x.clone(), x.clone());
        whole.process(&mut l, &mut r);
        let mut pieces = built(&s);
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
