//! Sidechain ducking (TASK-401, FR-176): a strip turned down while another strip — its key,
//! read before that strip's fader — plays, the bass making room for the kick.
//!
//! **The algorithm.** The key's two channels each through a second-order Butterworth high-pass
//! at `key_hp_hz` (so a key's rumble does not hold the duck), the louder of the two followed by
//! a peak detector (instant rise, a [`DETECTOR_RELEASE_MS`] fall). How far the key stands above
//! the threshold sets how far the strip is ducked, by a written law ([`duck_db`]): nothing at or
//! below the threshold, the full depth from [`FULL_DEPTH_DB`] above it, in a straight line (in
//! dB) between. The duck moves in straight lines in dB: down its full depth in `attack_ms`, held
//! `hold_ms` once the key falls away, and back up its full depth in `release_ms`. The strip's
//! two channels take the same gain.
//!
//! **Settings.** `depth_db` 0 … 48 dB, `threshold_db` −60 … 0 dBFS, `attack_ms` 0.1 … 50,
//! `hold_ms` 0 … 500, `release_ms` 10 … 2000, `key_hp_hz` 20 … 500 Hz. The depth glides; a
//! threshold or a time takes effect at once, the duck moving to it at its attack or release;
//! the key's corner takes effect at once (it shapes only the key, never the sound).
//!
//! **Bypass:** while the key stays below the threshold the gain is exactly 1 and the strip
//! passes bit for bit. [`Processor::process`], which has no key, hears a silent one: a duck
//! held releases, and the strip then passes bit for bit.
//!
//! **Readings:** [`Ducker::key_db`] (the detector, dBFS) and [`Ducker::reduction_db`] (the duck,
//! dB, positive). **Latency:** none.
//!
//! ⛔ **In Wavelyne it is the stock device *Wavelyne Ducker*** (Wavelyne's TASK-416,
//! FR-124): `wavelyne_dsp`'s `devices::ducker` runs this code on the gain alone and is handed
//! the key the track names (`InputRouting::key_from`) by the render graph, levelled with the
//! signal it ducks.

use std::f32::consts::FRAC_1_SQRT_2;

use crate::biquad::{Design, Shape, Stereo};
use crate::util::{db_to_gain, gain_to_db, held, Ballistics, Glide};
use crate::Processor;

/// How far above the threshold the key ducks the strip its full depth, dB.
pub const FULL_DEPTH_DB: f32 = 6.0;

/// The key detector's fall, ms: slow enough to ride over a low key's cycles, quick enough not
/// to hold the duck long after the key stops.
pub const DETECTOR_RELEASE_MS: f32 = 20.0;

/// A ducker's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct DuckerSettings {
    /// How far the strip is ducked at the full, 0 … 48 dB.
    pub depth_db: f32,
    /// The key's level where the ducking starts, −60 … 0 dBFS.
    pub threshold_db: f32,
    /// The time to duck the full depth, 0.1 … 50 ms.
    pub attack_ms: f32,
    /// How long the duck is held once the key falls away, 0 … 500 ms.
    pub hold_ms: f32,
    /// The time to come back the full depth, 10 … 2000 ms.
    pub release_ms: f32,
    /// The key's high-pass, 20 … 500 Hz.
    pub key_hp_hz: f32,
}

impl Default for DuckerSettings {
    fn default() -> Self {
        Self {
            depth_db: 12.0,
            threshold_db: -30.0,
            attack_ms: 2.0,
            hold_ms: 30.0,
            release_ms: 180.0,
            key_hp_hz: 60.0,
        }
    }
}

impl DuckerSettings {
    /// Every field held to its range; what is not a finite number is its default.
    pub fn clamped(self) -> Self {
        let d = Self::default();
        Self {
            depth_db: held(self.depth_db, 0.0, 48.0, d.depth_db),
            threshold_db: held(self.threshold_db, -60.0, 0.0, d.threshold_db),
            attack_ms: held(self.attack_ms, 0.1, 50.0, d.attack_ms),
            hold_ms: held(self.hold_ms, 0.0, 500.0, d.hold_ms),
            release_ms: held(self.release_ms, 10.0, 2000.0, d.release_ms),
            key_hp_hz: held(self.key_hp_hz, 20.0, 500.0, d.key_hp_hz),
        }
    }
}

/// How far a key `over_db` above the threshold ducks, 0 … 1 of the depth: the law.
fn amount(over_db: f32) -> f32 {
    (over_db / FULL_DEPTH_DB).clamp(0.0, 1.0)
}

/// The strip's gain in dB (0 or less) under a steady key at `key_db` (its peak, dBFS, after the
/// key's high-pass): what the card draws, the law the ducker runs.
pub fn duck_db(settings: &DuckerSettings, key_db: f32) -> f32 {
    let s = settings.clamped();
    let a = amount(key_db - s.threshold_db);
    if a > 0.0 {
        -s.depth_db * a
    } else {
        0.0
    }
}

/// The sidechain ducker.
#[derive(Clone, Debug)]
pub struct Ducker {
    sample_rate: f32,
    settings: DuckerSettings,
    depth_db: Glide,
    key_filter: Stereo,
    detector: Ballistics,
    /// The key's peak envelope, as a gain.
    key: f32,
    /// How far ducked now, 0 … 1 of the depth, and its steps per sample.
    duck: f32,
    attack_step: f32,
    release_step: f32,
    /// The hold, in samples, and what is left of it.
    hold: usize,
    hold_left: usize,
    reduction_db: f32,
}

impl Ducker {
    /// At `sample_rate`, at the default settings. Allocates nothing: any block length is taken
    /// as it comes.
    pub fn new(sample_rate: f32, _max_block: usize) -> Self {
        let settings = DuckerSettings::default();
        let mut ducker = Self {
            sample_rate,
            settings,
            depth_db: Glide::new(settings.depth_db, sample_rate),
            key_filter: Stereo::default(),
            detector: Ballistics::new(0.0, DETECTOR_RELEASE_MS, sample_rate),
            key: 0.0,
            duck: 0.0,
            attack_step: 1.0,
            release_step: 1.0,
            hold: 0,
            hold_left: 0,
            reduction_db: 0.0,
        };
        ducker.set_sample_rate(sample_rate);
        ducker
    }

    /// Takes `settings` (clamped): the depth glides, the rest is taken at once.
    pub fn set(&mut self, settings: &DuckerSettings) {
        let s = settings.clamped();
        self.depth_db.set(s.depth_db);
        if s.key_hp_hz != self.settings.key_hp_hz {
            self.key_filter.design = key_design(s.key_hp_hz, self.sample_rate);
        }
        self.settings = s;
        self.times();
    }

    /// The key's level now (its detector, after the high-pass), dBFS.
    pub fn key_db(&self) -> f32 {
        gain_to_db(self.key)
    }

    /// How far the strip is ducked now, dB (0 or more).
    pub fn reduction_db(&self) -> f32 {
        self.reduction_db
    }

    /// **Audio thread.** `left` and `right` in place, ducked by `key_left` and `key_right` (the
    /// key strip's signal before its fader, the same block). Any lengths: the strip's shorter
    /// side is processed, a key shorter than that heard as silence past its end. Never
    /// allocates.
    pub fn process_keyed(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        key_left: &[f32],
        key_right: &[f32],
    ) {
        let n = left.len().min(right.len());
        for (i, (l, r)) in left[..n].iter_mut().zip(&mut right[..n]).enumerate() {
            let kl = key_left.get(i).copied().unwrap_or(0.0);
            let kr = key_right.get(i).copied().unwrap_or(0.0);
            let gain = self.next_gain(kl, kr);
            if gain != 1.0 {
                *l *= gain;
                *r *= gain;
            }
        }
    }

    /// One sample of the key in, the strip's gain for that sample out (exactly 1 undocked).
    #[inline]
    fn next_gain(&mut self, key_left: f32, key_right: f32) -> f32 {
        let (kl, kr) = self.key_filter.run(key_left, key_right);
        self.key = self.detector.follow(self.key, kl.abs().max(kr.abs()));
        let target = amount(gain_to_db(self.key) - self.settings.threshold_db);
        if target >= self.duck {
            self.duck = (self.duck + self.attack_step).min(target);
            self.hold_left = self.hold;
        } else if self.hold_left > 0 {
            self.hold_left -= 1;
        } else {
            self.duck = (self.duck - self.release_step).max(target);
        }
        let depth = self.depth_db.next();
        self.reduction_db = depth * self.duck;
        if self.reduction_db > 0.0 {
            db_to_gain(-self.reduction_db)
        } else {
            1.0
        }
    }

    /// The attack's and release's steps and the hold's length at this rate.
    fn times(&mut self) {
        let per_ms = 0.001 * self.sample_rate.max(1.0);
        self.attack_step = 1.0 / (self.settings.attack_ms * per_ms).max(1.0);
        self.release_step = 1.0 / (self.settings.release_ms * per_ms).max(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let hold = (self.settings.hold_ms * per_ms).round() as usize;
        self.hold = hold;
    }
}

/// The key's high-pass at `hz`.
fn key_design(hz: f32, sample_rate: f32) -> Design {
    Design::new(Shape::HighPass, hz, FRAC_1_SQRT_2, 0.0, sample_rate)
}

impl Processor for Ducker {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.depth_db.set_sample_rate(sample_rate);
        self.detector = Ballistics::new(0.0, DETECTOR_RELEASE_MS, sample_rate);
        self.key_filter.design = key_design(self.settings.key_hp_hz, sample_rate);
        self.times();
        self.reset();
    }

    /// Silence, as new: no key heard, nothing ducked; the depth lands where it was set.
    fn reset(&mut self) {
        self.depth_db.jump(self.depth_db.target());
        self.key_filter.reset();
        self.key = 0.0;
        self.duck = 0.0;
        self.hold_left = 0;
        self.reduction_db = 0.0;
    }

    /// No key: heard as a silent one (a duck held releases; then bit for bit).
    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.process_keyed(left, right, &[], &[]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;
    use std::f32::consts::TAU;

    const RATE: f32 = 48_000.0;

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn samples(ms: f32) -> usize {
        (ms * 0.001 * RATE).round() as usize
    }

    #[allow(clippy::cast_precision_loss)]
    fn sine(hz: f32, amplitude: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| amplitude * (TAU * hz * i as f32 / RATE).sin())
            .collect()
    }

    fn ducker_at(settings: DuckerSettings) -> Ducker {
        let mut d = Ducker::new(RATE, 512);
        d.set(&settings);
        d.reset();
        d
    }

    /// In blocks of an uneven length, as a host might.
    fn run(d: &mut Ducker, left: &mut [f32], right: &mut [f32], key: &[f32]) {
        let mut start = 0;
        while start < left.len() {
            let end = (start + 300).min(left.len());
            let k = &key[start..end];
            d.process_keyed(&mut left[start..end], &mut right[start..end], k, k);
            start = end;
        }
    }

    const KICK_EVERY_MS: f32 = 500.0;
    const KICK_MS: f32 = 80.0;

    /// Kicks: 50 Hz bursts from −6 dBFS, decaying over 20 ms, 80 ms long, every 0.5 s.
    #[allow(clippy::cast_precision_loss)]
    fn kicks(n: usize) -> Vec<f32> {
        let (every, long) = (samples(KICK_EVERY_MS), samples(KICK_MS));
        (0..n)
            .map(|i| {
                let at = i % every;
                if at < long {
                    let t = at as f32 / RATE;
                    0.5 * (TAU * 50.0 * t).cos() * (-t / 0.02).exp()
                } else {
                    0.0
                }
            })
            .collect()
    }

    #[test]
    fn a_bass_is_ducked_its_depth_by_each_kick_and_comes_back() {
        // A release short enough to come back between kicks half a second apart.
        let s = DuckerSettings {
            release_ms: 50.0,
            ..DuckerSettings::default()
        };
        let mut d = ducker_at(s);
        let n = samples(4.0 * KICK_EVERY_MS);
        let bass = sine(60.0, 0.5, n);
        let (mut l, mut r) = (bass.clone(), bass.clone());
        run(&mut d, &mut l, &mut r, &kicks(n));
        let gain_db = |i: usize| 20.0 * (l[i] / bass[i]).log10();
        let away_from_zero = |i: &usize| bass[*i].abs() > 0.05;
        for kick in 0..4 {
            let onset = kick * samples(KICK_EVERY_MS);
            // Within the attack (+1 ms), the full depth (−1 dB) down, while the kick sounds.
            let ducked = onset + samples(s.attack_ms + 1.0)..onset + samples(15.0);
            for i in ducked.filter(away_from_zero) {
                assert!(gain_db(i) <= -(s.depth_db - 1.0), "kick {kick}, {i}");
            }
            assert_eq!(r[onset + samples(10.0)], l[onset + samples(10.0)]);
            // Back within 1 dB of unity by the hold and five releases after the kick.
            let back = onset + samples(KICK_MS + s.hold_ms + 5.0 * s.release_ms);
            for i in (back..onset + samples(KICK_EVERY_MS)).filter(away_from_zero) {
                assert!(gain_db(i) >= -1.0, "kick {kick}, {i}");
            }
        }
    }

    #[test]
    fn a_silent_key_or_none_passes_bit_for_bit() {
        let mut rng = Rng::new(9);
        // 400 ms: longer than the default hold and release (210 ms) and the detector's fall.
        let x: Vec<f32> = (0..19_200).map(|_| 0.5 * rng.next_bipolar()).collect();
        let (mut l, mut r) = (x.clone(), x.clone());
        let mut d = ducker_at(DuckerSettings::default());
        run(&mut d, &mut l, &mut r, &vec![0.0; x.len()]);
        assert!(l.iter().zip(&x).all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(r.iter().zip(&x).all(|(a, b)| a.to_bits() == b.to_bits()));

        // Ducked by a kick, then no key at all: the duck releases and the strip passes untouched.
        let n = samples(KICK_MS);
        let (mut l, mut r) = (x[..n].to_vec(), x[..n].to_vec());
        run(&mut d, &mut l, &mut r, &kicks(n));
        assert!(d.reduction_db() > 1.0);
        let (mut l, mut r) = (x.clone(), x.clone());
        d.process(&mut l, &mut r);
        assert_eq!(d.reduction_db(), 0.0);
        let (mut l, mut r) = (x.clone(), x.clone());
        d.process(&mut l, &mut r);
        assert!(l.iter().zip(&x).all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    #[test]
    fn the_key_reading_tracks_a_steady_key_and_the_duck_follows_the_law() {
        // A steady 1 kHz key at −20 dBFS: the reading within 1 dB; 10 dB over, the full depth.
        let mut d = ducker_at(DuckerSettings::default());
        let n = samples(500.0);
        let (mut l, mut r) = (vec![0.5; n], vec![0.5; n]);
        run(&mut d, &mut l, &mut r, &sine(1_000.0, 0.1, n));
        assert!((d.key_db() + 20.0).abs() < 1.0, "{}", d.key_db());
        assert!((d.reduction_db() - 12.0).abs() < 1e-3);

        // 3 dB over the threshold: half the depth, as the card's curve draws it.
        let mut d = ducker_at(DuckerSettings::default());
        let key = 10f32.powf(-27.0 / 20.0);
        run(&mut d, &mut l, &mut r, &sine(1_000.0, key, n));
        let drawn = duck_db(&DuckerSettings::default(), -27.0);
        assert!((drawn + 6.0).abs() < 1e-4);
        assert!(
            (d.reduction_db() + drawn).abs() < 0.5,
            "{}",
            d.reduction_db()
        );
    }

    #[test]
    fn the_law_ducks_nothing_below_the_threshold_and_the_depth_six_db_over() {
        let s = DuckerSettings::default();
        assert_eq!(duck_db(&s, -40.0), 0.0);
        assert_eq!(duck_db(&s, -30.0), 0.0);
        assert!((duck_db(&s, -24.0) + 12.0).abs() < 1e-5);
        assert!((duck_db(&s, 0.0) + 12.0).abs() < 1e-5);
        let held = DuckerSettings {
            depth_db: 99.0,
            attack_ms: f32::NAN,
            ..s
        }
        .clamped();
        assert_eq!((held.depth_db, held.attack_ms), (48.0, 2.0));
    }
}
