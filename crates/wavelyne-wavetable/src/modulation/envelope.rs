//! ⛔ **The AHDSR envelope** — attack, hold, decay, sustain, release.
//!
//! The attack is a straight line up; the decay and the release fall exponentially, reaching
//! 1/1,000 of the way (−60 dB) in the time they are set to, and a released voice is done under
//! −80 dB. The rates are re-solved once a control tick ([`Envelope::set_times`]) and the level is
//! advanced once a sample ([`Envelope::advance`]).

/// Where in its life it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Not sounding.
    Idle,
    /// Rising.
    Attack,
    /// At the top.
    Hold,
    /// Falling to the sustain.
    Decay,
    /// At the sustain.
    Sustain,
    /// Let go.
    Release,
}

/// The four times and the sustain, in seconds and `0 ..= 1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeTimes {
    /// Attack, seconds.
    pub attack: f64,
    /// Hold, seconds.
    pub hold: f64,
    /// Decay, seconds.
    pub decay: f64,
    /// Sustain, `0 ..= 1`.
    pub sustain: f64,
    /// Release, seconds.
    pub release: f64,
}

impl Default for EnvelopeTimes {
    fn default() -> Self {
        Self {
            attack: 0.001,
            hold: 0.0,
            decay: 0.5,
            sustain: 1.0,
            release: 0.02,
        }
    }
}

/// ⚠ The shortest release, so a zero release is a fast fade rather than a click.
const SHORTEST_RELEASE: f64 = 0.000_5;

/// `ln(1000)`: the decay and release reach −60 dB in their set time.
const SIXTY_DB: f64 = 6.907_755_278_982_137;

/// Where a released voice is done.
const FLOOR: f64 = 1e-4;

/// ⛔ One envelope.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Envelope {
    /// Where it is.
    stage: Stage,
    /// Its level, `0 ..= 1`.
    level: f64,
    /// Samples spent holding.
    held: u64,
    /// The attack's step a sample (`0` is no attack).
    attack_step: f64,
    /// The hold, in samples.
    hold_samples: u64,
    /// The decay's coefficient a sample.
    decay_coefficient: f64,
    /// The sustain.
    sustain: f64,
    /// The release's coefficient a sample.
    release_coefficient: f64,
    /// ⛔ How much longer this note's release rings (its release velocity).
    release_scale: f64,
}

impl Default for Envelope {
    fn default() -> Self {
        Self {
            stage: Stage::Idle,
            level: 0.0,
            held: 0,
            attack_step: 1.0,
            hold_samples: 0,
            decay_coefficient: 0.0,
            sustain: 1.0,
            release_coefficient: 0.0,
            release_scale: 1.0,
        }
    }
}

/// The per-sample coefficient that falls to 1/1,000 in `seconds`.
fn falling(seconds: f64, rate: f64) -> f64 {
    let samples = (seconds * rate).max(1.0);
    (-SIXTY_DB / samples).exp()
}

impl Envelope {
    /// ⛔ Re-solve its rates for `times` at `rate`. The audio thread: arithmetic only.
    pub fn set_times(&mut self, times: &EnvelopeTimes, rate: f64) {
        let rate = rate.max(1.0);
        let attack = times.attack.max(0.0) * rate;
        self.attack_step = if attack < 1.0 { 1.0 } else { 1.0 / attack };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let hold = (times.hold.max(0.0) * rate).round() as u64;
        self.hold_samples = hold;
        self.decay_coefficient = falling(times.decay.max(0.0), rate);
        self.sustain = times.sustain.clamp(0.0, 1.0);
        let release = (times.release * self.release_scale).max(SHORTEST_RELEASE);
        self.release_coefficient = falling(release, rate);
    }

    /// ⛔ The note starts. ⚠ From where it is — a retriggered voice rises from its own level, so
    /// it never jumps to zero first.
    pub fn trigger(&mut self) {
        self.stage = Stage::Attack;
        self.held = 0;
        self.release_scale = 1.0;
    }

    /// ⛔ The note is let go, its release `scale` times as long.
    pub fn release(&mut self, scale: f64) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
            self.release_scale = if scale.is_finite() {
                scale.clamp(0.25, 4.0)
            } else {
                1.0
            };
        }
    }

    /// Silent now.
    pub fn stop(&mut self) {
        self.stage = Stage::Idle;
        self.level = 0.0;
    }

    /// Where it is.
    #[must_use]
    pub const fn stage(&self) -> Stage {
        self.stage
    }

    /// Its level.
    #[must_use]
    pub const fn level(&self) -> f64 {
        self.level
    }

    /// Whether it has finished.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        self.stage == Stage::Idle
    }

    /// ⛔ **One sample**: the level after it.
    #[inline]
    pub fn advance(&mut self) -> f64 {
        match self.stage {
            Stage::Idle => self.level = 0.0,
            Stage::Attack => {
                self.level += self.attack_step;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = if self.hold_samples > 0 {
                        Stage::Hold
                    } else {
                        Stage::Decay
                    };
                }
            }
            Stage::Hold => {
                self.held += 1;
                if self.held >= self.hold_samples {
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.level = (self.level - self.sustain).mul_add(self.decay_coefficient, self.sustain);
                if (self.level - self.sustain).abs() < 1e-6 {
                    self.level = self.sustain;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.level = self.sustain,
            Stage::Release => {
                self.level *= self.release_coefficient;
                if self.level < FLOOR {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn run(envelope: &mut Envelope, samples: usize) -> f64 {
        let mut level = 0.0;
        for _ in 0..samples {
            level = envelope.advance();
        }
        level
    }

    #[test]
    fn it_rises_holds_falls_to_sustain_and_releases_to_silence() {
        let times = EnvelopeTimes {
            attack: 0.01,
            hold: 0.01,
            decay: 0.1,
            sustain: 0.5,
            release: 0.2,
        };
        let mut envelope = Envelope::default();
        envelope.set_times(&times, RATE);
        envelope.trigger();
        // Half way up after half the attack.
        assert!((run(&mut envelope, 240) - 0.5).abs() < 0.01);
        assert!((run(&mut envelope, 240) - 1.0).abs() < 1e-9);
        // Held at the top.
        assert!((run(&mut envelope, 400) - 1.0).abs() < 1e-9);
        // The decay falls 60 dB of its way in its time: from 1 to 0.5005.
        let after_decay = run(&mut envelope, 80 + 4_800);
        assert!((after_decay - 0.5).abs() < 0.001, "{after_decay}");
        envelope.release(1.0);
        envelope.set_times(&times, RATE);
        let after_release = run(&mut envelope, 9_600);
        assert!((after_release - 0.5e-3).abs() < 1e-4, "{after_release}");
        run(&mut envelope, 9_600);
        assert!(envelope.is_idle());
    }

    #[test]
    fn a_release_velocity_stretches_the_release() {
        let times = EnvelopeTimes {
            release: 0.1,
            ..EnvelopeTimes::default()
        };
        let level_after = |scale: f64| {
            let mut envelope = Envelope::default();
            envelope.set_times(&times, RATE);
            envelope.trigger();
            run(&mut envelope, 4_800);
            envelope.release(scale);
            envelope.set_times(&times, RATE);
            run(&mut envelope, 2_400)
        };
        assert!(level_after(2.0) > level_after(1.0));
        assert!(level_after(0.5) < level_after(1.0));
    }

    #[test]
    fn a_retrigger_rises_from_where_it_is() {
        let mut envelope = Envelope::default();
        envelope.set_times(
            &EnvelopeTimes {
                attack: 0.1,
                ..EnvelopeTimes::default()
            },
            RATE,
        );
        envelope.trigger();
        let mid = run(&mut envelope, 2_400);
        envelope.trigger();
        let next = envelope.advance();
        assert!(next > mid && next - mid < 0.001);
    }
}
