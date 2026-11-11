//! ⛔ **The four LFOs and the envelopes** (TASK-464; Freally Stratum's plan, FR-015).
//!
//! - **An LFO is a pure function of its clock**: the phase is `cycles` itself, the cycle's
//!   number seeds its random shapes. So it needs no state, a render started anywhere draws the
//!   same curve there, and the host's block size cannot move it.
//! - **An envelope** is advanced a sample at a time by the device — attack linear, decay and
//!   release a one-pole fall — with coefficients solved at every control tick.

use super::pcg::hashed_unit;

/// An LFO's shape — `controls::LFO_SHAPES`' order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LfoShape {
    /// A sine.
    #[default]
    Sine,
    /// A triangle.
    Triangle,
    /// A rising saw.
    Saw,
    /// A square.
    Square,
    /// A random value each cycle, glided to with a cosine.
    SmoothRandom,
    /// A random value each cycle, held.
    SampleAndHold,
}

impl LfoShape {
    /// The shape a selector's index names.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Triangle,
            2 => Self::Saw,
            3 => Self::Square,
            4 => Self::SmoothRandom,
            5 => Self::SampleAndHold,
            _ => Self::Sine,
        }
    }
}

/// ⛔ **An LFO's value, `-1.0 ..= 1.0`, at `cycles` cycles from its start** — seeded by `seed`
/// and its own `index`, so four LFOs on one seed draw four streams.
#[must_use]
pub fn lfo(shape: LfoShape, cycles: f64, seed: u64, index: u64) -> f64 {
    if !cycles.is_finite() {
        return 0.0;
    }
    let turn = cycles.floor();
    let phase = cycles - turn;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cycle = turn as i64 as u64;
    let random = |at: u64| hashed_unit(&[seed, index, at]).mul_add(2.0, -1.0);
    match shape {
        LfoShape::Sine => (core::f64::consts::TAU * phase).sin(),
        LfoShape::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
        LfoShape::Saw => phase.mul_add(2.0, -1.0),
        LfoShape::Square => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        LfoShape::SmoothRandom => {
            let (from, to) = (random(cycle), random(cycle.wrapping_add(1)));
            let ease = 0.5 * (1.0 - (core::f64::consts::PI * phase).cos());
            (to - from).mul_add(ease, from)
        }
        LfoShape::SampleAndHold => random(cycle),
    }
}

/// Where an envelope is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// Silent, not started.
    #[default]
    Idle,
    /// Rising.
    Attack,
    /// Falling to the sustain.
    Decay,
    /// Holding.
    Sustain,
    /// Falling to nothing.
    Release,
}

/// ⛔ **An envelope's coefficients**, solved from its controls at a control tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rates {
    /// How far the attack rises a sample.
    pub rise: f32,
    /// The decay's one-pole coefficient.
    pub fall: f32,
    /// The sustain, `0.0 ..= 1.0`.
    pub hold: f32,
    /// The release's one-pole coefficient.
    pub release: f32,
}

impl Rates {
    /// ⛔ From the controls: attack, decay and release in milliseconds, sustain `0 ..= 1`.
    /// ⚠ A decay or release reaches −60 dB in its time.
    #[must_use]
    pub fn of(attack_ms: f64, decay_ms: f64, sustain: f64, release_ms: f64, rate: f64) -> Self {
        let frames = |ms: f64| (ms * rate / 1_000.0).max(1.0);
        // ⚠ ln(1000): the one-pole reaches a thousandth of its start in `frames`.
        let pole = |ms: f64| (-6.907_755_278_982_137 / frames(ms)).exp();
        #[allow(clippy::cast_possible_truncation)]
        Self {
            rise: (1.0 / frames(attack_ms)) as f32,
            fall: pole(decay_ms) as f32,
            hold: sustain.clamp(0.0, 1.0) as f32,
            release: pole(release_ms) as f32,
        }
    }
}

/// ⛔ **One ADSR.**
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Adsr {
    /// Where it is.
    pub stage: Stage,
    /// Its value, `0.0 ..= 1.0`.
    pub value: f32,
    /// ⛔ TASK-437T: **its release stretched by a note-off's velocity**, or `None` for a key
    /// let go at no particular speed — whose release is the control's, to the bit.
    stretched: Option<Stretched>,
}

/// ⛔ A release `by` times as long as the control's: its pole, and the control's pole it was
/// worked from — worked again only when the control moves, never a `powf` a sample.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stretched {
    by: f32,
    pole: f32,
    pole_for: f32,
}

impl Stretched {
    /// The release pole for the control's `release`: a one-pole `by` times as long is its
    /// `1 / by`-th power.
    fn pole(&mut self, release: f32) -> f32 {
        if self.pole_for.to_bits() != release.to_bits() {
            self.pole = release.powf(1.0 / self.by);
            self.pole_for = release;
        }
        self.pole
    }
}

/// ⚠ Under this a releasing envelope is over.
const OVER: f32 = 1e-5;
/// ⚠ Within this of its sustain a decay has landed.
const LANDED: f32 = 1e-4;

impl Adsr {
    /// ⛔ Silent and finished: a voice not sounding.
    pub const IDLE: Self = Self {
        stage: Stage::Idle,
        value: 0.0,
        stretched: None,
    };

    /// The key goes down: from where it is, up.
    pub const fn on(&mut self) {
        self.stage = Stage::Attack;
        self.stretched = None;
    }

    /// The key comes up.
    pub fn off(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
        }
    }

    /// ⛔ **The key comes up, its release `stretch` times as long** — TASK-437T
    /// (`crate::device::release_stretch`). ⚠ At exactly 1.0 it is [`Self::off`].
    pub fn off_by(&mut self, stretch: f32) {
        if self.stage == Stage::Idle {
            return;
        }
        self.off();
        if stretch.is_finite() && stretch > 0.0 && stretch != 1.0 {
            self.stretched = Some(Stretched {
                by: stretch,
                pole: 0.0,
                pole_for: f32::NAN,
            });
        }
    }

    /// Whether it has finished.
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.stage == Stage::Idle
    }

    /// ⛔ **One sample**, answering the value.
    pub fn advance(&mut self, rates: &Rates) -> f32 {
        match self.stage {
            Stage::Idle => self.value = 0.0,
            Stage::Attack => {
                self.value += rates.rise;
                if self.value >= 1.0 {
                    self.value = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                // ⚠ Not `mul_add`: a software call on this build's target (`grain`'s header).
                self.value = rates.fall * (self.value - rates.hold) + rates.hold;
                // ⚠ Near its sustain an `f32` fall stalls a few hundred ulps short (a step under
                // half an ulp rounds back), so it lands within −80 dB rather than waiting for ever.
                if (self.value - rates.hold).abs() < LANDED {
                    self.value = rates.hold;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.value = rates.hold,
            Stage::Release => {
                let release = match self.stretched.as_mut() {
                    Some(stretched) => stretched.pole(rates.release),
                    None => rates.release,
                };
                self.value *= release;
                if self.value < OVER {
                    self.value = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_lfo_is_a_function_of_its_clock_alone() {
        for shape in [
            LfoShape::Sine,
            LfoShape::Triangle,
            LfoShape::Saw,
            LfoShape::Square,
            LfoShape::SmoothRandom,
            LfoShape::SampleAndHold,
        ] {
            for cycles in [0.0, 0.25, 1.7, 12.3] {
                let value = lfo(shape, cycles, 9, 1);
                assert!(
                    (-1.0..=1.0).contains(&value),
                    "{shape:?} at {cycles}: {value}"
                );
                assert_eq!(value, lfo(shape, cycles, 9, 1));
            }
        }
        assert!((lfo(LfoShape::Sine, 0.25, 0, 0) - 1.0).abs() < 1e-12);
        assert!((lfo(LfoShape::Triangle, 0.5, 0, 0) - 1.0).abs() < 1e-12);
        assert_eq!(lfo(LfoShape::Square, 0.75, 0, 0), -1.0);
        // ⚠ A held value holds through its cycle and changes at the next; two LFOs differ.
        let held = lfo(LfoShape::SampleAndHold, 3.1, 5, 0);
        assert_eq!(held, lfo(LfoShape::SampleAndHold, 3.9, 5, 0));
        assert_ne!(held, lfo(LfoShape::SampleAndHold, 4.1, 5, 0));
        assert_ne!(held, lfo(LfoShape::SampleAndHold, 3.1, 5, 1));
        // ⚠ The smooth random glides into the next cycle's value without a step.
        let before = lfo(LfoShape::SmoothRandom, 6.999_999, 5, 2);
        let after = lfo(LfoShape::SmoothRandom, 7.000_001, 5, 2);
        assert!((before - after).abs() < 1e-4);
    }

    #[test]
    fn an_envelope_rises_holds_and_falls_away_to_nothing() {
        let rates = Rates::of(10.0, 100.0, 0.5, 100.0, 48_000.0);
        let mut envelope = Adsr::default();
        envelope.on();
        let mut peak = 0.0f32;
        for _ in 0..480 {
            peak = peak.max(envelope.advance(&rates));
        }
        assert!((peak - 1.0).abs() < 1e-6);
        for _ in 0..48_000 {
            envelope.advance(&rates);
        }
        assert_eq!(envelope.stage, Stage::Sustain);
        assert!((envelope.value - 0.5).abs() < 1e-6);
        envelope.off();
        let mut frames = 0;
        while !envelope.is_over() && frames < 48_000 {
            envelope.advance(&rates);
            frames += 1;
        }
        assert!(envelope.is_over());
        // ⚠ From a half to a hundred-thousandth: ln(5·10⁴)/ln(10³) of 100 ms, about 7,500 frames.
        assert!((6_500..8_500).contains(&frames), "{frames}");
    }
}
