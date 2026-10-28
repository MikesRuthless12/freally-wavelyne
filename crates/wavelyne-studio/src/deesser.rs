//! The de-esser (owner instructions 153, 157 (5); roadmap TASK-398, PRD FR-173): turns a voice's
//! "s" down. Its card draws the band the detector hears ([`band_response_db`]) over the live
//! spectrum, and the reduction scrolling.
//!
//! **The detector** hears a band of the mono sum: a cookbook band-pass at `hz` (4–12 kHz), `q` its
//! width (0.5–4), 0 dB at its centre. Its peak envelope rises in 0.5 ms and falls in 60 ms, and the
//! reduction follows one written law: **every decibel over the threshold (−60…0 dBFS) is taken, up
//! to the range (0–24 dB)** — `reduction = clamp(level − threshold, 0, range)` — so an "s" is held
//! at the threshold until the range runs out, then turned down by the range.
//!
//! **What is turned down,** by the gain `g = 10^(−reduction / 20)`:
//!
//! - *split* (the default): only the band, `out = x + (g − 1) · band(x)` in each channel (the band
//!   run per channel at the detector's design; the detector hears their mean, which is the band of
//!   the mono sum);
//! - *wide*: the whole sound, `out = g · x`;
//! - *listen*: the band itself, `out = band(x)` — what the detector hears, and what the split mode
//!   takes its share of.
//!
//! **Turned.** Frequency and Q glide in octaves, threshold and range in decibels, over the mixer's
//! 30 ms, taken every [`SEGMENT`] samples (counted across blocks, so any block lengths give the
//! same bits). Wide and listen switch at the block's edge.
//!
//! **Bypass is exact.** With nothing over the threshold (or a range of 0 dB) and not listening,
//! the output is the input bit for bit.
//!
//! **Latency:** none (no look-ahead: the 0.5 ms attack lets the very start of an "s" through).

use crate::biquad::{Design, Shape, Stereo};
use crate::eq::SEGMENT;
use crate::util::{db_to_gain, gain_to_db, held, Ballistics, Glide};
use crate::Processor;

/// The detector's rise and fall: fast enough to catch an "s", slow enough not to ripple on it.
const ATTACK_MS: f32 = 0.5;
const RELEASE_MS: f32 = 60.0;

/// The de-esser's card.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct DeEsserSettings {
    /// The band's centre, 4–12 kHz.
    pub hz: f32,
    /// The band's width as a Q, 0.5–4.
    pub q: f32,
    /// The band's level over which it reduces, −60…0 dBFS.
    pub threshold_db: f32,
    /// The most it reduces, 0–24 dB.
    pub range_db: f32,
    /// The whole sound turned down instead of only the band.
    pub wide: bool,
    /// The band heard alone.
    pub listen: bool,
}

impl Default for DeEsserSettings {
    fn default() -> Self {
        Self {
            hz: 6_500.0,
            q: 1.4,
            threshold_db: -28.0,
            range_db: 6.0,
            wide: false,
            listen: false,
        }
    }
}

impl DeEsserSettings {
    /// Every field held to its range; one not a finite number takes its default.
    pub fn clamped(self) -> Self {
        let d = Self::default();
        Self {
            hz: held(self.hz, 4_000.0, 12_000.0, d.hz),
            q: held(self.q, 0.5, 4.0, d.q),
            threshold_db: held(self.threshold_db, -60.0, 0.0, d.threshold_db),
            range_db: held(self.range_db, 0.0, 24.0, d.range_db),
            ..self
        }
    }
}

/// The band the detector hears (and the split mode turns down).
fn band_design(hz: f32, q: f32, sample_rate: f32) -> Design {
    Design::new(Shape::BandPass, hz, q, 0.0, sample_rate)
}

/// The band the detector hears, in dB at `hz` and `sample_rate`: the card's curve, from the design
/// the processor runs.
pub fn band_response_db(settings: &DeEsserSettings, hz: f32, sample_rate: f32) -> f32 {
    let settings = settings.clamped();
    band_design(settings.hz, settings.q, sample_rate).magnitude_db(hz, sample_rate)
}

/// The de-esser on a strip's rack.
#[derive(Clone, Debug)]
pub struct DeEsser {
    rate: f32,
    /// As last set: the exact values once the glides land, and the switches.
    set: DeEsserSettings,
    /// `log2` of the frequency and of the Q (they glide in octaves).
    octave: Glide,
    log_q: Glide,
    threshold_db: Glide,
    range_db: Glide,
    band: Stereo,
    detector: Ballistics,
    envelope: f32,
    reduction_db: f32,
    /// Samples left before the next segment begins (0: the next sample begins one).
    until_segment: usize,
}

impl DeEsser {
    /// At `sample_rate`, the card's defaults. Nothing is buffered, so `max_block` is unused.
    pub fn new(sample_rate: f32, _max_block: usize) -> Self {
        let set = DeEsserSettings::default();
        Self {
            rate: sample_rate,
            set,
            octave: Glide::new(set.hz.log2(), sample_rate),
            log_q: Glide::new(set.q.log2(), sample_rate),
            threshold_db: Glide::new(set.threshold_db, sample_rate),
            range_db: Glide::new(set.range_db, sample_rate),
            band: Stereo::new(band_design(set.hz, set.q, sample_rate)),
            detector: Ballistics::new(ATTACK_MS, RELEASE_MS, sample_rate),
            envelope: 0.0,
            reduction_db: 0.0,
            until_segment: 0,
        }
    }

    /// The card's settings, clamped: the values glide, the switches change at once.
    pub fn set(&mut self, settings: &DeEsserSettings) {
        self.set = settings.clamped();
        self.octave.set(self.set.hz.log2());
        self.log_q.set(self.set.q.log2());
        self.threshold_db.set(self.set.threshold_db);
        self.range_db.set(self.set.range_db);
    }

    /// How far it turns the "s" down now, dB (0 or more): the card's scrolling reduction.
    pub fn reduction_db(&self) -> f32 {
        self.reduction_db
    }

    /// The detector's level, dBFS: the band's peak envelope.
    pub fn detector_db(&self) -> f32 {
        gain_to_db(self.envelope)
    }

    /// The band's design now: the glides' while they move, exactly the set values once they land.
    fn redesign(&mut self) {
        let hz = if self.octave.moving() {
            self.octave.value().exp2()
        } else {
            self.set.hz
        };
        let q = if self.log_q.moving() {
            self.log_q.value().exp2()
        } else {
            self.set.q
        };
        self.band.design = band_design(hz, q, self.rate);
    }

    /// A segment begins: the glides moved on by [`SEGMENT`] samples, the band recomputed if it
    /// moved.
    fn update(&mut self) {
        if self.octave.advance(SEGMENT) | self.log_q.advance(SEGMENT) {
            self.redesign();
        }
        self.threshold_db.advance(SEGMENT);
        self.range_db.advance(SEGMENT);
    }

    fn run(&mut self, left: &mut [f32], right: &mut [f32]) {
        let (threshold_db, range_db) = (self.threshold_db.value(), self.range_db.value());
        let threshold = db_to_gain(threshold_db);
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (band_l, band_r) = self.band.run(*l, *r);
            let heard = (0.5 * (band_l + band_r)).abs();
            self.envelope = self.detector.follow(self.envelope, heard);
            self.reduction_db = if self.envelope > threshold {
                (gain_to_db(self.envelope) - threshold_db).clamp(0.0, range_db)
            } else {
                0.0
            };
            if self.set.listen {
                (*l, *r) = (band_l, band_r);
            } else if self.reduction_db > 0.0 {
                let g = db_to_gain(-self.reduction_db);
                if self.set.wide {
                    *l *= g;
                    *r *= g;
                } else {
                    *l += (g - 1.0) * band_l;
                    *r += (g - 1.0) * band_r;
                }
            }
        }
    }
}

impl Processor for DeEsser {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.rate = sample_rate;
        for glide in [
            &mut self.octave,
            &mut self.log_q,
            &mut self.threshold_db,
            &mut self.range_db,
        ] {
            glide.set_sample_rate(sample_rate);
        }
        self.detector = Ballistics::new(ATTACK_MS, RELEASE_MS, sample_rate);
        self.reset();
    }

    fn reset(&mut self) {
        for glide in [
            &mut self.octave,
            &mut self.log_q,
            &mut self.threshold_db,
            &mut self.range_db,
        ] {
            glide.jump(glide.target());
        }
        self.redesign();
        self.band.reset();
        self.envelope = 0.0;
        self.reduction_db = 0.0;
        self.until_segment = 0;
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let len = left.len().min(right.len());
        let mut at = 0;
        while at < len {
            if self.until_segment == 0 {
                self.update();
                self.until_segment = SEGMENT;
            }
            let end = at + self.until_segment.min(len - at);
            self.run(&mut left[at..end], &mut right[at..end]);
            self.until_segment -= end - at;
            at = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;
    use std::f64::consts::PI;

    const RATE: f32 = 48_000.0;
    /// The burst: 0.2–0.8 s.
    const BURST: std::ops::Range<usize> = 9_600..38_400;
    /// Where it is measured, settled: 0.5–0.6 s, 700 cycles of 7 kHz and 30 of 300 Hz.
    const WINDOW: std::ops::Range<usize> = 24_000..28_800;

    fn sine(hz: f64, i: usize) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let t = i as f64 / f64::from(RATE);
        (2.0 * PI * hz * t).sin()
    }

    /// A vowel's 300 Hz (0.3) with a 7 kHz "s" (0.5) over it during [`BURST`], 1 s.
    fn vowel_and_s() -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation)]
        let at = |i: usize| {
            let s = if BURST.contains(&i) {
                0.5 * sine(7_000.0, i)
            } else {
                0.0
            };
            (0.3 * sine(300.0, i) + s) as f32
        };
        (0..48_000).map(at).collect()
    }

    /// `hz`'s amplitude in `x` over [`WINDOW`] (a whole number of its cycles: one exact DFT bin).
    fn amplitude(x: &[f32], hz: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for i in WINDOW {
            let phase = 2.0 * PI * hz * f64::from(u32::try_from(i).unwrap()) / f64::from(RATE);
            re += f64::from(x[i]) * phase.cos();
            im += f64::from(x[i]) * phase.sin();
        }
        #[allow(clippy::cast_precision_loss)]
        let n = WINDOW.len() as f64;
        2.0 * (re * re + im * im).sqrt() / n
    }

    /// How far `hz` came out from `input` to `output` over [`WINDOW`], dB.
    fn change_db(input: &[f32], output: &[f32], hz: f64) -> f64 {
        20.0 * (amplitude(output, hz) / amplitude(input, hz)).log10()
    }

    fn de_esser(settings: DeEsserSettings) -> DeEsser {
        let mut d = DeEsser::new(RATE, 512);
        d.set(&settings);
        d.reset();
        d
    }

    /// `out[from..to]` through `d` in place, in blocks of 512, the same in both channels.
    fn run(d: &mut DeEsser, out: &mut [f32], from: usize, to: usize) {
        let mut copy = out[from..to].to_vec();
        for (l, r) in out[from..to].chunks_mut(512).zip(copy.chunks_mut(512)) {
            d.process(l, r);
        }
    }

    fn at_7k(wide: bool, listen: bool) -> DeEsserSettings {
        DeEsserSettings {
            hz: 7_000.0,
            wide,
            listen,
            ..DeEsserSettings::default()
        }
    }

    #[test]
    fn an_s_over_a_vowel_loses_the_range_and_the_vowel_stays() {
        let input = vowel_and_s();
        let mut d = de_esser(at_7k(false, false));
        let mut out = input.clone();
        run(&mut d, &mut out, 0, WINDOW.end);
        // Mid-burst the band peaks near −6 dBFS, 22 dB over the threshold: the full range.
        assert!(
            (d.reduction_db() - 6.0).abs() < 1e-3,
            "{}",
            d.reduction_db()
        );
        // (The 0.5 ms attack settles a little under the band's peak: about −6.25 dBFS.)
        assert!((d.detector_db() + 6.0).abs() < 1.0, "{}", d.detector_db());
        run(&mut d, &mut out, WINDOW.end, input.len());
        let s = change_db(&input, &out, 7_000.0);
        let vowel = change_db(&input, &out, 300.0);
        assert!((s + 6.0).abs() < 1.5, "the s by {s} dB");
        assert!(vowel.abs() < 0.5, "the vowel by {vowel} dB");
        // Before the burst the band (the vowel's leak, −41 dBFS) is under the threshold.
        assert_eq!(out[..BURST.start - 1], input[..BURST.start - 1]);
    }

    #[test]
    fn wide_turns_everything_down_and_listen_plays_the_band() {
        let input = vowel_and_s();
        let mut out = input.clone();
        run(&mut de_esser(at_7k(true, false)), &mut out, 0, input.len());
        let (s, vowel) = (
            change_db(&input, &out, 7_000.0),
            change_db(&input, &out, 300.0),
        );
        assert!((s + 6.0).abs() < 1.5, "wide: the s by {s} dB");
        assert!((vowel + 6.0).abs() < 0.5, "wide: the vowel by {vowel} dB");

        let mut out = input.clone();
        run(&mut de_esser(at_7k(false, true)), &mut out, 0, input.len());
        let (s, vowel) = (
            change_db(&input, &out, 7_000.0),
            change_db(&input, &out, 300.0),
        );
        assert!(s.abs() < 0.5, "listen: the s by {s} dB");
        // The band reads −30.6 dB at 300 Hz.
        assert!(vowel < -20.0, "listen: the vowel by {vowel} dB");
    }

    #[test]
    fn under_the_threshold_it_passes_the_input_bit_for_bit() {
        let mut rng = Rng::new(17);
        let left: Vec<f32> = (0..48_000).map(|_| 0.005 * rng.next_bipolar()).collect();
        let right: Vec<f32> = (0..48_000).map(|_| 0.005 * rng.next_bipolar()).collect();
        let mut d = DeEsser::new(RATE, 512);
        let (mut l, mut r) = (left.clone(), right.clone());
        for (cl, cr) in l.chunks_mut(300).zip(r.chunks_mut(300)) {
            d.process(cl, cr);
        }
        let bits = |x: &[f32]| x.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&l), bits(&left));
        assert_eq!(bits(&r), bits(&right));
        assert_eq!(d.reduction_db(), 0.0);
        assert!(d.detector_db() < -28.0);
    }

    #[test]
    fn the_card_draws_the_band_the_detector_hears() {
        let settings = at_7k(false, false);
        assert!(band_response_db(&settings, 7_000.0, RATE).abs() < 1e-3);
        // The cookbook's band-pass an octave below: |H|² = (w/Q)² / ((1 − w²)² + (w/Q)²).
        let rate = f64::from(RATE);
        let w = (PI * 3_500.0 / rate).tan() / (PI * 7_000.0 / rate).tan();
        let wq = w / 1.4;
        let expected = 10.0 * (wq * wq / ((1.0 - w * w).powi(2) + wq * wq)).log10();
        let drawn = f64::from(band_response_db(&settings, 3_500.0, RATE));
        assert!(
            (drawn - expected).abs() < 0.05,
            "{drawn} against {expected}"
        );
        // Out of range, held: 20 kHz is 12 kHz.
        let high = DeEsserSettings {
            hz: 20_000.0,
            ..settings
        };
        assert!(band_response_db(&high, 12_000.0, RATE).abs() < 1e-3);
    }

    #[test]
    fn any_block_lengths_give_the_same_bits_while_it_moves() {
        let input = vowel_and_s();
        let pass = |sizes: &[usize]| {
            let mut d = de_esser(at_7k(false, false));
            d.set(&DeEsserSettings {
                hz: 5_000.0,
                q: 3.0,
                threshold_db: -40.0,
                range_db: 12.0,
                ..at_7k(false, false)
            });
            let (mut l, mut r) = (input.clone(), input.clone());
            let (mut at, mut i) = (0, 0);
            while at < l.len() {
                let end = (at + sizes[i % sizes.len()]).min(l.len());
                d.process(&mut l[at..end], &mut r[at..end]);
                at = end;
                i += 1;
            }
            (l, r)
        };
        assert_eq!(pass(&[48_000]), pass(&[1, 0, 15, 511, 4_097]));
        let mut d = DeEsser::new(RATE, 512);
        d.process(&mut [], &mut []);
        d.process(&mut [0.5; 3], &mut [0.5; 2]);
    }

    #[test]
    fn clamped_holds_every_field_to_its_range() {
        let wild = DeEsserSettings {
            hz: 100.0,
            q: f32::NAN,
            threshold_db: 12.0,
            range_db: f32::INFINITY,
            wide: true,
            listen: true,
        };
        let held = wild.clamped();
        assert_eq!(held.hz, 4_000.0);
        assert_eq!(held.q, 1.4);
        assert_eq!(held.threshold_db, 0.0);
        assert_eq!(held.range_db, 6.0);
        assert!(held.wide && held.listen);
        let low = DeEsserSettings {
            hz: 1e5,
            q: 0.0,
            threshold_db: -100.0,
            range_db: -3.0,
            ..DeEsserSettings::default()
        };
        let held = low.clamped();
        assert_eq!(
            (held.hz, held.q, held.threshold_db, held.range_db),
            (12_000.0, 0.5, -60.0, 0.0)
        );
        assert_eq!(
            DeEsserSettings::default().clamped(),
            DeEsserSettings::default()
        );
    }
}
