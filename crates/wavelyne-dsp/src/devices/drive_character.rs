//! ⛔⛔ **THE SEVEN DRIVE CHARACTERS** `Wavelyne Phaser` and `Wavelyne Filter`
//! share — TASK-644 and TASK-645.
//!
//! ▶ Their references share one saturation stage with seven characters, from
//! the cleanest to the most pumped (`builderNotes.filterFreakStyles`). They are
//! matched here by behaviour, each named ours:
//!
//! | Character | what it does |
//! |---|---|
//! | `Clean` | the widest undistorted range, then a hard clip |
//! | `Low Warm` | a smooth knee weighted to the low end |
//! | `Low Squeeze` | the same, more compressed |
//! | `Smooth` | a smooth broadband knee |
//! | `Bright Clip` | the top end exaggerated into the clip, then put back |
//! | `Lopsided` | heavy asymmetric clipping |
//! | `Pump` | extreme pumping compression ahead of a soft knee |
//!
//! ⛔ **One stage, read by both devices — never a copy each.** ⚠ Every
//! character is unit gain at small signals and zero at zero, so silence stays
//! silence and a quiet signal passes as it was; the drive in front is what
//! pushes it.

use crate::filter::{Band, OnePole, Svf};

/// ⛔ The characters, in the selector's order — `Off` first, so a device whose
/// stage is new sounds as it did until one is picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Character {
    /// No stage at all.
    Off,
    /// Clean to a hard clip.
    Clean,
    /// A smooth knee weighted to the lows.
    LowWarm,
    /// The same, more compressed.
    LowSqueeze,
    /// A smooth broadband knee.
    Smooth,
    /// The top end exaggerated into the clip.
    BrightClip,
    /// Heavy asymmetric clipping.
    Lopsided,
    /// Pumping compression ahead of a soft knee.
    Pump,
}

impl Character {
    /// The labels, in the selector's order.
    pub(crate) const NAMES: &'static [&'static str] = &[
        "Off",
        "Clean",
        "Low Warm",
        "Low Squeeze",
        "Smooth",
        "Bright Clip",
        "Lopsided",
        "Pump",
    ];

    /// The character at a selector's index; past the end is `Off`.
    pub(crate) const fn at(index: usize) -> Self {
        match index {
            1 => Self::Clean,
            2 => Self::LowWarm,
            3 => Self::LowSqueeze,
            4 => Self::Smooth,
            5 => Self::BrightClip,
            6 => Self::Lopsided,
            7 => Self::Pump,
            _ => Self::Off,
        }
    }
}

/// Where the low-weighted characters split, in hertz.
const LOW_SPLIT_HZ: f64 = 300.0;
/// How far the bright character lifts the top before it clips, in decibels.
const BRIGHT_LIFT_DB: f64 = 12.0;
/// Where the bright character's lift starts, in hertz.
const BRIGHT_CORNER_HZ: f64 = 2_500.0;
/// The bias the lopsided character clips with.
const LOPSIDED_BIAS: f64 = 0.35;

/// ⛔ **One channel's stage**: the character's state (its split, its emphasis
/// and its pump).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DriveStage {
    /// The low split.
    low: OnePole,
    /// The bright character's lift in front of the clip.
    lift: Svf,
    /// The same lift taken back out after it.
    unlift: Svf,
    /// The pump's level detector.
    pump: f64,
    /// The pump's attack and release coefficients.
    pump_attack: f64,
    /// Its release.
    pump_release: f64,
}

impl DriveStage {
    /// ⛔ Ready at `sample_rate`. Allocates nothing.
    pub(crate) fn prepare(&mut self, sample_rate: f64) {
        self.low = OnePole::new(LOW_SPLIT_HZ, sample_rate);
        self.lift = Svf::new(
            Band::high_shelf(
                BRIGHT_CORNER_HZ,
                core::f64::consts::FRAC_1_SQRT_2,
                BRIGHT_LIFT_DB,
            ),
            sample_rate,
        );
        self.unlift = Svf::new(
            Band::high_shelf(
                BRIGHT_CORNER_HZ,
                core::f64::consts::FRAC_1_SQRT_2,
                -BRIGHT_LIFT_DB,
            ),
            sample_rate,
        );
        self.pump_attack = crate::filter::time_coefficient(0.002, sample_rate);
        self.pump_release = crate::filter::time_coefficient(0.25, sample_rate);
        self.reset();
    }

    /// Empty.
    pub(crate) fn reset(&mut self) {
        self.low.reset();
        self.lift.reset();
        self.unlift.reset();
        self.pump = 0.0;
    }

    /// ⛔⛔ **One sample through `character`, driven by `drive` (a gain)** and
    /// put back down by it, so the drive sets how hard the knee is reached and
    /// not how loud the result is. ⚠ `Off` passes the sample untouched.
    pub(crate) fn process(&mut self, x: f64, character: Character, drive: f64) -> f64 {
        if character == Character::Off || !x.is_finite() {
            return if x.is_finite() { x } else { 0.0 };
        }
        let drive = drive.max(1e-3);
        let pushed = x * drive;
        let shaped = match character {
            Character::Off => pushed,
            Character::Clean => pushed.clamp(-1.0, 1.0),
            Character::LowWarm | Character::LowSqueeze => {
                // ⛔ The lows take the knee; the highs ride above them, gentler.
                let low = self.low.process(pushed);
                let high = pushed - low;
                let (low_gain, squeeze) = if character == Character::LowWarm {
                    (2.0, 1.0)
                } else {
                    (3.0, 2.0)
                };
                let lows = (low * low_gain).tanh() / low_gain;
                let highs = (high * squeeze).tanh() / squeeze;
                // ⚠ The squeeze compresses the sum as well: a ratio, not a clip.
                let sum = lows + highs;
                if character == Character::LowSqueeze {
                    sum / (1.0 + 0.5 * sum.abs())
                } else {
                    sum
                }
            }
            Character::Smooth => pushed.tanh(),
            Character::BrightClip => {
                let lifted = self.lift.process(pushed);
                self.unlift.process(lifted.clamp(-1.0, 1.0))
            }
            Character::Lopsided => {
                // ⛔ Biased into a hard knee: the positive side clips far sooner
                // than the negative, and the bias is taken back out so zero
                // stays zero.
                let rest = LOPSIDED_BIAS.tanh();
                let slope = 1.0 - rest * rest;
                let biased = (pushed + LOPSIDED_BIAS).clamp(-1.5, 0.75);
                (biased.tanh() - rest) / slope
            }
            Character::Pump => {
                // ⛔ A fast detector riding a heavy gain cut, released slowly:
                // the level breathes back up between hits.
                let level = pushed.abs();
                let coefficient = if level > self.pump {
                    self.pump_attack
                } else {
                    self.pump_release
                };
                self.pump = coefficient.mul_add(self.pump - level, level);
                let gain = 1.0 / 4.0f64.mul_add(self.pump, 1.0);
                (pushed * gain).tanh()
            }
        };
        shaped / drive
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn tone(level: f64, frames: usize) -> Vec<f64> {
        crate::testing::sine(1_000.0, level, frames, RATE)
    }

    #[test]
    fn every_character_passes_a_quiet_signal_and_silence() {
        // ⛔ Unit gain at small signals, zero at zero.
        for index in 0..Character::NAMES.len() {
            let character = Character::at(index);
            let mut stage = DriveStage::default();
            stage.prepare(RATE);
            let out: Vec<f64> = tone(0.001, 9_600)
                .iter()
                .map(|x| stage.process(*x, character, 1.0))
                .collect();
            let level = crate::testing::magnitude_at(&out[4_800..], 1_000.0, RATE);
            assert!(
                (level / 0.001 - 1.0).abs() < 0.05,
                "{:?} moved a quiet tone to {level}",
                character
            );
            let mut stage = DriveStage::default();
            stage.prepare(RATE);
            assert!(
                (0..1_000).all(|_| stage.process(0.0, character, 4.0) == 0.0),
                "{character:?} made something of silence"
            );
        }
    }

    #[test]
    fn the_seven_are_seven_different_curves() {
        let takes: Vec<Vec<f64>> = (1..Character::NAMES.len())
            .map(|index| {
                let mut stage = DriveStage::default();
                stage.prepare(RATE);
                tone(0.8, 9_600)
                    .iter()
                    .map(|x| stage.process(*x, Character::at(index), 4.0))
                    .collect()
            })
            .collect();
        for first in 0..takes.len() {
            for second in (first + 1)..takes.len() {
                let difference: f64 = takes[first][4_800..]
                    .iter()
                    .zip(&takes[second][4_800..])
                    .map(|(a, b)| (a - b).abs())
                    .sum();
                assert!(
                    difference > 1.0,
                    "characters {} and {} are one curve",
                    first + 1,
                    second + 1
                );
            }
        }
    }

    #[test]
    fn the_clean_one_is_clean_until_it_clips() {
        let mut stage = DriveStage::default();
        stage.prepare(RATE);
        assert!((stage.process(0.9, Character::Clean, 1.0) - 0.9).abs() < 1e-12);
        assert!((stage.process(3.0, Character::Clean, 1.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn the_lopsided_one_clips_one_side_sooner() {
        let mut stage = DriveStage::default();
        stage.prepare(RATE);
        let up = stage.process(2.0, Character::Lopsided, 1.0);
        let down = -stage.process(-2.0, Character::Lopsided, 1.0);
        assert!(
            down > up * 1.3,
            "both sides clipped alike: +{up:.3}, −{down:.3}"
        );
    }

    #[test]
    fn the_pump_turns_a_loud_passage_down() {
        let mut stage = DriveStage::default();
        stage.prepare(RATE);
        let out: Vec<f64> = tone(0.9, 24_000)
            .iter()
            .map(|x| stage.process(*x, Character::Pump, 2.0))
            .collect();
        let early = out[..240].iter().fold(0.0_f64, |m, s| m.max(s.abs()));
        let late = out[12_000..].iter().fold(0.0_f64, |m, s| m.max(s.abs()));
        assert!(
            late < early * 0.8,
            "it never pumped: {early:.3} then {late:.3}"
        );
    }
}
