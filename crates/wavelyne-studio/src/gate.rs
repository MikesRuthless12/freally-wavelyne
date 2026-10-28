//! The gate (owner instructions 153, 157 (5); roadmap TASK-398, PRD FR-173): shuts out what plays
//! between the phrases (a mic's hiss, a drum's spill). Its card draws the level scrolling against
//! the open and close lines, the closed spans shaded.
//!
//! **The detector** hears the mono sum through a side high-pass (20–2000 Hz, a second-order
//! Butterworth, so a rumble never holds it open), its peak followed at once and let go over 10 ms.
//!
//! **Open and closed.** It opens on the sample whose level reaches the threshold (−80…0 dBFS). It
//! closes once the level has stayed under the close line — the threshold less the hysteresis
//! (0–12 dB) — for the hold (0–500 ms); a level between the two lines changes nothing, so a sound
//! hovering at the threshold never chatters.
//!
//! **The gain** moves between 1 (open) and the range below it (0–80 dB, closed): opening, it rises
//! evenly in level over the attack (0.05–50 ms, from fully closed); closing, it falls evenly in
//! decibels over the release (5–2000 ms, the whole range). A change of settings is taken at once:
//! none touches the sound directly, for the gain still moves at the attack's and release's pace.
//!
//! **Bypass is exact.** Open (the gain exactly 1), or with a range of 0 dB, the output is the input
//! bit for bit. A new gate starts closed.
//!
//! **Latency:** none (no look-ahead: the attack starts on the sample that crosses the threshold).

use crate::biquad::{Design, Shape, State};
use crate::util::{db_to_gain, gain_to_db, held, Ballistics};
use crate::Processor;

/// How fast the detector lets go of a peak (its fall's time constant): a 1 kHz tone's level
/// ripples 0.4 dB between its peaks.
const DETECTOR_RELEASE_MS: f32 = 10.0;

/// The side high-pass's Q: Butterworth, flat.
const SIDE_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// The gate's card.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct GateSettings {
    /// The level that opens it, −80…0 dBFS.
    pub threshold_db: f32,
    /// How far closed turns the sound down, 0–80 dB.
    pub range_db: f32,
    /// How long it takes to open from fully closed, 0.05–50 ms.
    pub attack_ms: f32,
    /// How long it stays open once the level is under the close line, 0–500 ms.
    pub hold_ms: f32,
    /// How long it takes to close, the whole range, 5–2000 ms.
    pub release_ms: f32,
    /// How far under the threshold the close line sits, 0–12 dB.
    pub hysteresis_db: f32,
    /// The side high-pass's corner, 20–2000 Hz.
    pub side_hp_hz: f32,
}

impl Default for GateSettings {
    fn default() -> Self {
        Self {
            threshold_db: -50.0,
            range_db: 80.0,
            attack_ms: 1.0,
            hold_ms: 50.0,
            release_ms: 150.0,
            hysteresis_db: 4.0,
            side_hp_hz: 80.0,
        }
    }
}

impl GateSettings {
    /// Every field held to its range; one not a finite number takes its default.
    pub fn clamped(self) -> Self {
        let d = Self::default();
        Self {
            threshold_db: held(self.threshold_db, -80.0, 0.0, d.threshold_db),
            range_db: held(self.range_db, 0.0, 80.0, d.range_db),
            attack_ms: held(self.attack_ms, 0.05, 50.0, d.attack_ms),
            hold_ms: held(self.hold_ms, 0.0, 500.0, d.hold_ms),
            release_ms: held(self.release_ms, 5.0, 2_000.0, d.release_ms),
            hysteresis_db: held(self.hysteresis_db, 0.0, 12.0, d.hysteresis_db),
            side_hp_hz: held(self.side_hp_hz, 20.0, 2_000.0, d.side_hp_hz),
        }
    }
}

/// The gate on a strip's rack.
#[derive(Clone, Debug)]
pub struct Gate {
    rate: f32,
    settings: GateSettings,
    side: Design,
    side_state: State,
    detector: Ballistics,
    envelope: f32,
    /// The open and close lines, as levels.
    open_level: f32,
    close_level: f32,
    /// The hold in samples, and what is left of it.
    hold: usize,
    hold_left: usize,
    open: bool,
    /// The gain now, and closed.
    gain: f32,
    floor: f32,
    /// Opening, added each sample; closing, the multiplier each sample.
    rise: f32,
    fall: f32,
}

impl Gate {
    /// At `sample_rate`, the card's defaults, closed. Nothing is buffered, so `max_block` is unused.
    pub fn new(sample_rate: f32, _max_block: usize) -> Self {
        let mut gate = Self {
            rate: sample_rate,
            settings: GateSettings::default(),
            side: Design::IDENTITY,
            side_state: State::default(),
            detector: Ballistics::new(0.0, DETECTOR_RELEASE_MS, sample_rate),
            envelope: 0.0,
            open_level: 1.0,
            close_level: 1.0,
            hold: 0,
            hold_left: 0,
            open: false,
            gain: 1.0,
            floor: 1.0,
            rise: 1.0,
            fall: 1.0,
        };
        gate.configure();
        gate.gain = gate.floor;
        gate
    }

    /// The card's settings, clamped, taken at once.
    pub fn set(&mut self, settings: &GateSettings) {
        self.settings = settings.clamped();
        self.configure();
    }

    /// The detector's level, dBFS: the card's scrolling line.
    pub fn level_db(&self) -> f32 {
        gain_to_db(self.envelope)
    }

    /// Whether it is open (or holding).
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The gain it applies now, dB: 0 open, −range closed.
    pub fn gain_db(&self) -> f32 {
        gain_to_db(self.gain)
    }

    /// The settings at the rate: the side filter, the lines, the hold and the gain's paces.
    fn configure(&mut self) {
        let s = self.settings;
        let per_ms = self.rate.max(1.0) * 0.001;
        self.side = Design::new(Shape::HighPass, s.side_hp_hz, SIDE_Q, 0.0, self.rate);
        self.detector = Ballistics::new(0.0, DETECTOR_RELEASE_MS, self.rate);
        self.open_level = db_to_gain(s.threshold_db);
        self.close_level = db_to_gain(s.threshold_db - s.hysteresis_db);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let hold = (s.hold_ms * per_ms).round() as usize;
        self.hold = hold;
        self.hold_left = self.hold_left.min(hold);
        self.floor = db_to_gain(-s.range_db);
        self.rise = 1.0 / (s.attack_ms * per_ms).max(1.0);
        self.fall = db_to_gain(-s.range_db / (s.release_ms * per_ms).max(1.0));
    }

    /// Open, holding or closed, by the level just followed.
    fn decide(&mut self) {
        if self.envelope >= self.open_level {
            self.open = true;
        }
        if self.envelope >= self.close_level {
            self.hold_left = self.hold;
        } else if self.open {
            if self.hold_left == 0 {
                self.open = false;
            } else {
                self.hold_left -= 1;
            }
        }
    }

    /// The gain one sample on toward open or closed; it lands exactly on either.
    fn move_gain(&mut self) {
        let target = if self.open { 1.0 } else { self.floor };
        if self.gain < target {
            self.gain = (self.gain + self.rise).min(target);
        } else if self.gain > target {
            let next = self.gain * self.fall;
            // A fall too slow for `f32` to show (a sliver of range over a long release) lands.
            self.gain = if next < self.gain {
                next.max(target)
            } else {
                target
            };
        }
    }
}

impl Processor for Gate {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.rate = sample_rate;
        self.configure();
        self.reset();
    }

    fn reset(&mut self) {
        self.side_state.reset();
        self.envelope = 0.0;
        self.open = false;
        self.hold_left = 0;
        self.gain = self.floor;
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let side = self.side_state.run(&self.side, 0.5 * (*l + *r));
            self.envelope = self.detector.follow(self.envelope, side.abs());
            self.decide();
            self.move_gain();
            if self.gain != 1.0 {
                *l *= self.gain;
                *r *= self.gain;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;
    use std::f64::consts::PI;

    const RATE: f32 = 48_000.0;
    /// The default attack (1 ms) and hold (50 ms), in samples.
    const ATTACK: usize = 48;
    const HOLD: usize = 2_400;

    fn wave(i: usize, db: f64, hz: f64, cosine: bool) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let phase = 2.0 * PI * hz * i as f64 / f64::from(RATE);
        let unit = if cosine { phase.cos() } else { phase.sin() };
        #[allow(clippy::cast_possible_truncation)]
        let x = (10f64.powf(db / 20.0) * unit) as f32;
        x
    }

    fn gate(settings: GateSettings) -> Gate {
        let mut g = Gate::new(RATE, 512);
        g.set(&settings);
        g.reset();
        g
    }

    fn rms(x: &[f32]) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let n = x.len() as f64;
        (x.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / n).sqrt()
    }

    #[test]
    fn a_gap_is_shut_by_the_range_and_the_phrases_pass_untouched() {
        // A −10 dBFS phrase (0–0.5 s), −60 dBFS noise (0.5–1.5 s), the phrase again (1.5–2 s);
        // each phrase starts on its peak (a cosine), so it opens on its first sample.
        let mut rng = Rng::new(7);
        let gap = 24_000..72_000;
        let input: Vec<f32> = (0..96_000)
            .map(|i| {
                if gap.contains(&i) {
                    0.001 * rng.next_bipolar()
                } else {
                    wave(i, -10.0, 1_000.0, true)
                }
            })
            .collect();
        let mut g = gate(GateSettings::default());
        let (mut l, mut r) = (input.clone(), input.clone());
        for (cl, cr) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
            g.process(cl, cr);
        }
        // Open within the attack (+1 sample) of each phrase, then bit for bit to its end.
        for phrase in [0..24_000, 72_000..96_000] {
            let open = phrase.start + ATTACK + 1;
            assert_ne!(
                l[phrase.start + ATTACK / 2],
                input[phrase.start + ATTACK / 2]
            );
            assert_eq!(l[open..phrase.end], input[open..phrase.end]);
            assert_eq!(r[open..phrase.end], input[open..phrase.end]);
        }
        // Well after the hold and release (closed by about 0.75 s): down by the range.
        let closed = 48_000..72_000;
        let down = 20.0 * (rms(&l[closed.clone()]) / rms(&input[closed])).log10();
        assert!((down + 80.0).abs() < 1.0, "the gap down by {down} dB");
    }

    /// How many times a 1 kHz tone wobbling ±2 dB (3 Hz) around a −30 dBFS threshold opens or
    /// closes the gate in 2 s, with no hold.
    fn toggles(hysteresis_db: f32) -> usize {
        let mut g = gate(GateSettings {
            threshold_db: -30.0,
            hysteresis_db,
            hold_ms: 0.0,
            ..GateSettings::default()
        });
        let mut was = g.is_open();
        let mut count = 0;
        for i in 0..96_000 {
            #[allow(clippy::cast_precision_loss)]
            let wobble = 2.0 * (2.0 * PI * 3.0 * i as f64 / f64::from(RATE)).sin();
            let x = wave(i, -30.0 + wobble, 1_000.0, false);
            g.process(&mut [x], &mut [x]);
            if g.is_open() != was {
                count += 1;
                was = g.is_open();
            }
        }
        count
    }

    #[test]
    fn a_tone_wobbling_at_the_threshold_never_chatters() {
        // Its level never falls 4 dB under the threshold: it opens once and stays open.
        assert_eq!(toggles(4.0), 1);
        // Without the hysteresis it would chatter.
        assert!(toggles(0.0) > 2);
    }

    #[test]
    fn the_hold_keeps_it_open_after_the_level_drops() {
        let mut g = gate(GateSettings::default());
        let mut open = Vec::new();
        let mut under = None;
        for i in 0..48_000 {
            let x = if i < 12_000 {
                wave(i, -10.0, 1_000.0, true)
            } else {
                0.0
            };
            g.process(&mut [x], &mut [x]);
            open.push(g.is_open());
            if i >= 12_000 && under.is_none() && g.envelope < g.close_level {
                under = Some(i);
            }
        }
        let under = under.expect("the level fell under the close line");
        assert!(open[under..under + HOLD].iter().all(|&o| o), "held open");
        assert!(!open[under + HOLD], "closed once the hold ran out");
        assert!(g.level_db() < -54.0);
        assert!((g.gain_db() + 80.0).abs() < 1e-3, "{}", g.gain_db());
    }

    #[test]
    fn any_block_lengths_give_the_same_bits() {
        let mut rng = Rng::new(3);
        let input: Vec<f32> = (0..48_000)
            .map(|i| {
                let x = if (10_000..30_000).contains(&i) {
                    0.2
                } else {
                    0.001
                };
                x * rng.next_bipolar()
            })
            .collect();
        let pass = |sizes: &[usize]| {
            let mut g = gate(GateSettings::default());
            let (mut l, mut r) = (input.clone(), input.clone());
            let (mut at, mut i) = (0, 0);
            while at < l.len() {
                let end = (at + sizes[i % sizes.len()]).min(l.len());
                g.process(&mut l[at..end], &mut r[at..end]);
                at = end;
                i += 1;
            }
            (l, r)
        };
        assert_eq!(pass(&[48_000]), pass(&[1, 0, 17, 512, 3_001]));
        let mut g = Gate::new(RATE, 512);
        g.process(&mut [], &mut []);
        g.process(&mut [0.5; 3], &mut [0.5; 2]);
    }

    #[test]
    fn no_range_passes_everything_bit_for_bit() {
        let mut rng = Rng::new(5);
        let input: Vec<f32> = (0..9_600).map(|_| 0.001 * rng.next_bipolar()).collect();
        let mut g = gate(GateSettings {
            range_db: 0.0,
            ..GateSettings::default()
        });
        let (mut l, mut r) = (input.clone(), input.clone());
        g.process(&mut l, &mut r);
        assert!(!g.is_open());
        assert_eq!(g.gain_db(), 0.0);
        let bits = |x: &[f32]| x.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&l), bits(&input));
        assert_eq!(bits(&r), bits(&input));
    }

    #[test]
    fn clamped_holds_every_field_to_its_range() {
        let wild = GateSettings {
            threshold_db: 6.0,
            range_db: 200.0,
            attack_ms: 0.0,
            hold_ms: -1.0,
            release_ms: 1e9,
            hysteresis_db: 20.0,
            side_hp_hz: 1.0,
        };
        assert_eq!(
            wild.clamped(),
            GateSettings {
                threshold_db: 0.0,
                range_db: 80.0,
                attack_ms: 0.05,
                hold_ms: 0.0,
                release_ms: 2_000.0,
                hysteresis_db: 12.0,
                side_hp_hz: 20.0,
            }
        );
        let broken = GateSettings {
            threshold_db: f32::NAN,
            range_db: f32::INFINITY,
            attack_ms: f32::NAN,
            hold_ms: f32::NEG_INFINITY,
            release_ms: f32::NAN,
            hysteresis_db: f32::NAN,
            side_hp_hz: f32::NAN,
        };
        assert_eq!(broken.clamped(), GateSettings::default());
        assert_eq!(GateSettings::default().clamped(), GateSettings::default());
    }
}
