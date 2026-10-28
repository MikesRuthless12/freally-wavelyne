//! Syllables (FR-161): a voice rapping or counting, each syllable's onset at its vowel — where
//! a rapper's beat is felt. Nothing is recognised: no word, no speaker.
//!
//! 1. **The speech band:** the input band-passed 300 Hz–3 kHz (where the vowels' first two
//!    formants are; a fricative's hiss and the room's rumble mostly not), its energy on 10 ms
//!    frames.
//! 2. **Nuclei:** the envelope's peaks standing [`SYLLABLE_PROMINENCE_DB`] over the valley
//!    before them, louder than [`SYLLABLE_MIN_DB`], at least [`SYLLABLE_GAP_MS`] apart (the
//!    louder kept), decided once the envelope has fallen the prominence again or the gap has
//!    passed.
//! 3. **Voiced only:** a nucleus with no pitch (YIN, a voice's range) is a breath or noise —
//!    left out.
//! 4. **Placed at the vowel's onset:** back from the nucleus, where the band's energy (over
//!    10 ms, centred) first reached [`SYLLABLE_ONSET_SHARE`] of the nucleus's — its vowel's
//!    attack under way, after the consonant, whose burst or murmur stays under it.
//!
//! [`SYLLABLE_ONSET_SHARE`]: super::SYLLABLE_ONSET_SHARE
//! [`SYLLABLE_PROMINENCE_DB`]: super::SYLLABLE_PROMINENCE_DB
//! [`SYLLABLE_MIN_DB`]: super::SYLLABLE_MIN_DB
//! [`SYLLABLE_GAP_MS`]: super::SYLLABLE_GAP_MS

use super::frames::{db, samples, Biquad, Frames};
use super::pitch::{self, Yin};
use super::{
    Detected, ListenKind, SYLLABLE_GAP_MS, SYLLABLE_MIN_DB, SYLLABLE_ONSET_SHARE,
    SYLLABLE_PROMINENCE_DB, SYLLABLE_RISE_MS,
};

/// A nucleus found, waiting to be sure of.
#[derive(Clone, Copy, Debug)]
struct Nucleus {
    /// Its 10 ms frame's centre (a sample).
    at: u64,
    db: f32,
}

/// The syllable detector at one rate.
pub struct Syllables {
    /// The band-pass: a high-pass at 300 Hz and a low-pass at 3 kHz (second order each).
    sections: [Biquad; 2],
    /// The band-passed input, ringed (`mask` its size less one), and how many samples it holds.
    band: Vec<f32>,
    mask: usize,
    filtered: u64,
    hop_buf: Vec<f32>,
    /// The 10 ms frame being summed: its length, how far in, its sum.
    frame: u64,
    in_frame: u64,
    sum: f64,
    /// The envelope since the last nucleus: its lowest (the valley), and the candidate.
    valley: f32,
    candidate: Option<Nucleus>,
    /// The last nucleus handed on (its centre), for the gap.
    last: Option<u64>,
    gap: u64,
    rise: u64,
    yin: Yin,
}

impl Syllables {
    /// A syllable detector at `rate`, fed every `hop` samples. Allocates.
    // ⚠ `pitch::range` has a range for every pitched kind, and a voice is one.
    #[allow(clippy::expect_used)]
    pub fn new(rate: f32, hop: usize) -> Self {
        let ms = |m: f32| samples(m, rate) as u64;
        let (lo, hi) = pitch::range(ListenKind::Sung).expect("a voice's range");
        let size = (ms(400.0) as usize).next_power_of_two();
        Self {
            sections: [
                Biquad::high(rate, 300.0, std::f64::consts::FRAC_1_SQRT_2),
                Biquad::low(rate, 3_000.0, std::f64::consts::FRAC_1_SQRT_2),
            ],
            band: vec![0.0; size],
            mask: size - 1,
            filtered: 0,
            hop_buf: vec![0.0; hop],
            frame: ms(10.0).max(1),
            in_frame: 0,
            sum: 0.0,
            valley: f32::MAX,
            candidate: None,
            last: None,
            gap: ms(SYLLABLE_GAP_MS),
            rise: ms(SYLLABLE_RISE_MS),
            yin: Yin::new(rate, lo, hi),
        }
    }

    /// How many past samples it reads (the voicing check, a gap after its nucleus).
    pub fn reach(&self) -> usize {
        self.yin.reach() + 2 * self.gap as usize + self.frame as usize
    }

    /// One hop: `frames` has just taken `hop` samples more. Each syllable it is now sure of goes
    /// to `out`.
    pub fn hop(&mut self, frames: &Frames, out: &mut impl FnMut(Detected)) {
        let end = frames.end();
        let hop = self.hop_buf.len();
        let mut buf = std::mem::take(&mut self.hop_buf);
        frames.copy(end - hop as u64, &mut buf);
        for &x in &buf {
            let y = self
                .sections
                .iter_mut()
                .fold(f64::from(x), |v, s| s.step(v));
            self.band[self.filtered as usize & self.mask] = y as f32;
            self.filtered += 1;
            self.sum += y * y;
            self.in_frame += 1;
            if self.in_frame == self.frame {
                let level = db(self.sum / self.frame as f64);
                let centre = self.filtered - self.frame / 2;
                self.in_frame = 0;
                self.sum = 0.0;
                self.envelope(frames, centre, level, out);
            }
        }
        self.hop_buf = buf;
    }

    /// One 10 ms frame of the envelope, centred on `at`.
    fn envelope(&mut self, frames: &Frames, at: u64, level: f32, out: &mut impl FnMut(Detected)) {
        if let Some(c) = self.candidate {
            // Sure of it: the envelope has fallen the prominence again, or a gap has passed.
            if level <= c.db - SYLLABLE_PROMINENCE_DB || at >= c.at + self.gap {
                self.candidate = None;
                self.valley = level;
                self.decide(frames, c, out);
            } else if level > c.db {
                self.candidate = Some(Nucleus { at, db: level });
                return;
            } else {
                return;
            }
        }
        self.valley = self.valley.min(level);
        if level >= SYLLABLE_MIN_DB && level >= self.valley + SYLLABLE_PROMINENCE_DB {
            self.candidate = Some(Nucleus { at, db: level });
        }
    }

    /// A nucleus heard whole: handed on as a syllable if voiced and far enough from the last.
    fn decide(&mut self, frames: &Frames, n: Nucleus, out: &mut impl FnMut(Detected)) {
        if self.last.is_some_and(|last| n.at < last + self.gap) {
            return;
        }
        // Voiced: a pitch over the window centred on the nucleus (or ending now).
        let end = (n.at + self.yin.span() as u64 / 2).min(frames.end());
        if self.yin.estimate_at(frames, end).is_none() {
            return;
        }
        let at = self.vowel_onset(n);
        self.last = Some(n.at);
        out(Detected::Onset {
            at,
            level_db: n.db.round().clamp(-128.0, 127.0) as i8,
        });
    }

    /// Where the band's energy (10 ms, centred) first reached [`SYLLABLE_ONSET_SHARE`] of the
    /// nucleus's on the way up to `n` — searched back from it at most
    /// [`SYLLABLE_RISE_MS`](super::SYLLABLE_RISE_MS).
    fn vowel_onset(&self, n: Nucleus) -> u64 {
        let half_w = self.frame / 2;
        let band = |i: u64| f64::from(self.band[i as usize & self.mask]);
        // The nucleus's mean square (a level in dBFS reads `10·log10(2·ms)`), times the share.
        let target = 10f64.powf(f64::from(n.db) / 10.0) / 2.0 * f64::from(SYLLABLE_ONSET_SHARE);
        // The window's mean square centred on `i`, slid back a sample at a time.
        let from = n.at.saturating_sub(self.rise).max(half_w);
        let mut i = n.at;
        let mut sum: f64 = (i - half_w..i + half_w).map(|j| band(j).powi(2)).sum();
        let len = (2 * half_w) as f64;
        while i > from {
            if sum / len < target {
                return i;
            }
            // Slide back one sample: in comes i − half_w − 1, out goes i + half_w − 1.
            sum += band(i - half_w - 1).powi(2) - band(i + half_w - 1).powi(2);
            i -= 1;
        }
        from
    }

    /// Forgets everything heard.
    pub fn reset(&mut self) {
        for s in &mut self.sections {
            s.reset();
        }
        self.band.fill(0.0);
        self.filtered = 0;
        self.in_frame = 0;
        self.sum = 0.0;
        self.valley = f32::MAX;
        self.candidate = None;
        self.last = None;
    }
}
