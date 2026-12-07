//! ⛔ **The DAHDSR envelope** — delay, attack, hold, decay, sustain, release, each moving stage
//! on a curve of its own, gated, once through, or looping.
//!
//! - **Every moving stage bends by its own curve** ([`EnvelopeTimes::attack_curve`] and its
//!   siblings, `-1 ..= 1`): 0 is a straight line, positive starts fast and eases in, negative
//!   starts slow. A shaped stage **arrives at its target exactly in its set time**, on
//!   `(1 − e^(−ku)) / (1 − e^(−k))` with `k = curve × 2 ln 1000`.
//! - ⛔ **The defaults are the classic laws, exactly as before** (TASK-669 kept every old sound):
//!   an attack of curve 0 is the straight rise it always was (`1 / (attack × rate)` a sample, to
//!   one), and a decay or release of curve ½ is the classic exponential approach — 60 dB of the
//!   way in its time, done within a millionth of the sustain (a decay) or under −80 dB (a
//!   release). Every other curve is the shaped family above, whose ½ is that same exponential
//!   stretched by a thousandth so it lands on time.
//! - ⛔ **Per sample it is one multiply-add**: the curve is run as a one-pole toward a target set
//!   just past the stage's end. The rates are re-solved once a control tick
//!   ([`Envelope::set_times`]); a stage whose time or target moves under it carries on from where
//!   it is, on the rest of its curve, so modulating a time never makes it jump.
//! - **The attack rises from where it is** — a retriggered voice never drops to zero first — and
//!   takes its share of the attack time. **The delay holds where it is.**
//! - **Modes**: *Gated* sustains while the key is held; *One Shot* runs attack, hold and decay
//!   and then releases on its own, whatever the key does; *Looping* goes back to the attack at
//!   the end of each decay while the key is held.

/// Where in its life it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Not sounding.
    Idle,
    /// Waiting to rise.
    Delay,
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

/// How the envelope runs. ⚠ Order is `params::modulation::ENVELOPE_MODES`'.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EnvelopeMode {
    /// Sustains while the key is held.
    #[default]
    Gated,
    /// Attack, hold, decay, then its release, whatever the key does.
    OneShot,
    /// Back to the attack after every decay while the key is held.
    Looping,
}

impl EnvelopeMode {
    /// The mode at a selector's index; past the end is Gated.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::OneShot,
            2 => Self::Looping,
            _ => Self::Gated,
        }
    }
}

/// The times, the sustain, the curves and the mode, in seconds, `0 ..= 1` and `-1 ..= 1`.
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
    /// The wait before the attack, seconds.
    pub delay: f64,
    /// The attack's curve, `-1 ..= 1`.
    pub attack_curve: f64,
    /// The decay's curve.
    pub decay_curve: f64,
    /// The release's curve.
    pub release_curve: f64,
    /// How it runs.
    pub mode: EnvelopeMode,
}

impl Default for EnvelopeTimes {
    fn default() -> Self {
        Self {
            attack: 0.001,
            hold: 0.0,
            decay: 0.5,
            sustain: 1.0,
            release: 0.02,
            delay: 0.0,
            attack_curve: 0.0,
            decay_curve: 0.5,
            release_curve: 0.5,
            mode: EnvelopeMode::Gated,
        }
    }
}

/// ⚠ The shortest release, so a zero release is a fast fade rather than a click.
const SHORTEST_RELEASE: f64 = 0.000_5;

/// `2 ln(1000)`: a curve of ½ is 60 dB of the way in the stage's time.
const CURVE_RANGE: f64 = 2.0 * 6.907_755_278_982_137;

/// ⛔ One moving stage: from `a` to `b` over `length` samples on curve `k`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Segment {
    /// Where it started.
    a: f64,
    /// Where it arrives.
    b: f64,
    /// Its length, in samples.
    length: f64,
    /// Its steepness (`0` straight).
    k: f64,
    /// A straight stage's step a sample.
    step: f64,
    /// A curved stage's coefficient a sample.
    coefficient: f64,
    /// A curved stage's one-pole target, just past `b`.
    target: f64,
}

impl Segment {
    /// From `a` to `b` over `length` samples, steepness `k`.
    fn new(a: f64, b: f64, length: f64, k: f64) -> Self {
        let length = length.max(1.0);
        let mut segment = Self {
            a,
            b,
            length,
            k,
            ..Self::default()
        };
        if k.abs() < 1e-4 {
            segment.step = (b - a) / length;
        } else {
            segment.coefficient = (-k / length).exp();
            segment.target = a + (b - a) / (1.0 - (-k).exp());
        }
        segment
    }

    /// One sample on from `level`.
    #[inline]
    fn next(&self, level: f64) -> f64 {
        if self.k.abs() < 1e-4 {
            level + self.step
        } else {
            (level - self.target) * self.coefficient + self.target
        }
    }
}

/// ⛔ One envelope.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Envelope {
    /// Where it is.
    stage: Stage,
    /// Its level, `0 ..= 1`.
    level: f64,
    /// Samples into the stage (or the segment, once re-based).
    count: f64,
    /// The moving stage's segment.
    segment: Segment,
    /// ⛔ What the moving stage was asked for, whole: its target, length and steepness — what a
    /// new tick's values are compared with.
    asked: (f64, f64, f64),
    /// How much of the moving stage was done when its segment last began.
    progress: f64,
    /// The attack's share of the whole attack, fixed when it began (it rises from where it is).
    share: f64,
    /// The delay, in samples.
    delay_samples: f64,
    /// The whole attack (zero to one), in samples.
    attack_samples: f64,
    /// The hold, in samples.
    hold_samples: f64,
    /// The decay, in samples.
    decay_samples: f64,
    /// The sustain.
    sustain: f64,
    /// The release, in samples (its scale applied).
    release_samples: f64,
    /// The three curves' steepness.
    curves: [f64; 3],
    /// How it runs.
    mode: EnvelopeMode,
    /// ⛔ How much longer this note's release rings (its release velocity).
    release_scale: f64,
    /// Whether the key is held (a looping envelope loops only then).
    held: bool,
    /// ⛔ Which of attack, decay and release run their classic law (their default curves).
    classic: [bool; 3],
    /// Whether the moving stage it is in runs on [`Self::segment`] (a shaped stage).
    shaped: bool,
    /// The classic attack's step a sample.
    attack_step: f64,
    /// The classic decay's coefficient a sample.
    decay_coefficient: f64,
    /// The classic release's.
    release_coefficient: f64,
}

/// `ln(1000)`: the classic decay and release reach −60 dB in their set time.
const SIXTY_DB: f64 = 6.907_755_278_982_137;

/// Where a classic release is done.
const FLOOR: f64 = 1e-4;

/// The classic per-sample coefficient that falls to 1/1,000 in `seconds`.
fn falling(seconds: f64, rate: f64) -> f64 {
    let samples = (seconds * rate).max(1.0);
    (-SIXTY_DB / samples).exp()
}

impl Default for Envelope {
    fn default() -> Self {
        Self {
            stage: Stage::Idle,
            level: 0.0,
            count: 0.0,
            segment: Segment::default(),
            asked: (0.0, 0.0, 0.0),
            progress: 0.0,
            share: 1.0,
            delay_samples: 0.0,
            attack_samples: 1.0,
            hold_samples: 0.0,
            decay_samples: 1.0,
            sustain: 1.0,
            release_samples: 1.0,
            curves: [0.0, CURVE_RANGE / 2.0, CURVE_RANGE / 2.0],
            mode: EnvelopeMode::Gated,
            release_scale: 1.0,
            held: false,
            classic: [true; 3],
            shaped: false,
            attack_step: 1.0,
            decay_coefficient: 0.0,
            release_coefficient: 0.0,
        }
    }
}

/// A time in seconds as samples at `rate`, never negative or not a number.
fn samples(seconds: f64, rate: f64) -> f64 {
    if seconds.is_finite() {
        (seconds.max(0.0) * rate).round()
    } else {
        0.0
    }
}

/// A curve control (`-1 ..= 1`) as a steepness.
fn steepness(curve: f64) -> f64 {
    if curve.is_finite() {
        curve.clamp(-1.0, 1.0) * CURVE_RANGE
    } else {
        0.0
    }
}

impl Envelope {
    /// ⛔ Re-solve its rates for `times` at `rate`. The audio thread: arithmetic only. A moving
    /// stage whose length, target or curve changed carries on from where it is.
    pub fn set_times(&mut self, times: &EnvelopeTimes, rate: f64) {
        let rate = if rate.is_finite() {
            rate.max(1.0)
        } else {
            48_000.0
        };
        self.delay_samples = samples(times.delay, rate);
        self.attack_samples = samples(times.attack, rate);
        self.hold_samples = samples(times.hold, rate);
        self.decay_samples = samples(times.decay, rate);
        self.sustain = if times.sustain.is_finite() {
            times.sustain.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let release = if times.release.is_finite() {
            times.release
        } else {
            0.0
        };
        self.release_samples = samples((release * self.release_scale).max(SHORTEST_RELEASE), rate);
        self.curves = [
            steepness(times.attack_curve),
            steepness(times.decay_curve),
            steepness(times.release_curve),
        ];
        self.mode = times.mode;
        // ⛔ The classic laws, as they always were: unrounded times, nothing re-based.
        self.classic = [
            times.attack_curve == 0.0,
            times.decay_curve == 0.5,
            times.release_curve == 0.5,
        ];
        let attack = times.attack.max(0.0) * rate;
        self.attack_step = if attack.is_finite() && attack >= 1.0 {
            1.0 / attack
        } else {
            1.0
        };
        self.decay_coefficient = falling(times.decay.max(0.0), rate);
        self.release_coefficient =
            falling((release * self.release_scale).max(SHORTEST_RELEASE), rate);
        // ⚠ A moving stage told something new carries on from where it is, on the rest of its
        // new curve: the tail of `(1 − e^(−ku)) / (1 − e^(−k))` from `u = done` is the same
        // curve at `k × (1 − done)`. A classic stage turned shaped starts its curve from here; a
        // shaped one turned classic carries on by its classic law from where it is.
        if self.asked_now().is_none() {
            self.shaped = false;
        }
        if let Some(asked) = self.asked_now() {
            if !self.shaped {
                self.shaped = true;
                self.progress = 0.0;
                self.count = 0.0;
                self.asked = asked;
                self.segment = Segment::new(self.level, asked.0, asked.1, asked.2);
                return;
            }
            let (b, length, k) = self.asked;
            let moved = (asked.0 - b).abs() > 1e-12
                || (asked.1 - length).abs() > 1e-9
                || (asked.2 - k).abs() > 1e-12;
            if moved {
                let into = (self.count / self.segment.length).clamp(0.0, 1.0);
                let done = into * (1.0 - self.progress) + self.progress;
                let rest = 1.0 - done;
                self.segment = Segment::new(self.level, asked.0, asked.1 * rest, asked.2 * rest);
                self.asked = asked;
                self.progress = done;
                self.count = 0.0;
            }
        }
    }

    /// What the shaped moving stage it is in asks for now, whole: its target, length and
    /// steepness (`None` in a classic stage or a still one).
    fn asked_now(&self) -> Option<(f64, f64, f64)> {
        match self.stage {
            Stage::Attack if !self.classic[0] => {
                Some((1.0, self.attack_samples * self.share, self.curves[0]))
            }
            Stage::Decay if !self.classic[1] => {
                Some((self.sustain, self.decay_samples, self.curves[1]))
            }
            Stage::Release if !self.classic[2] => Some((0.0, self.release_samples, self.curves[2])),
            _ => None,
        }
    }

    /// Into `stage`, from where it is.
    fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.count = 0.0;
        self.progress = 0.0;
        self.shaped = false;
        match stage {
            Stage::Attack => {
                self.share = (1.0 - self.level).max(0.0);
                if !self.classic[0] && self.attack_samples * self.share < 1.0 {
                    self.level = 1.0;
                    self.enter(Stage::Hold);
                    return;
                }
            }
            Stage::Hold => {
                if self.hold_samples < 1.0 {
                    self.enter(Stage::Decay);
                }
                return;
            }
            Stage::Sustain => {
                self.level = self.sustain;
                return;
            }
            Stage::Idle => {
                self.level = 0.0;
                return;
            }
            Stage::Delay | Stage::Decay | Stage::Release => {}
        }
        if let Some(asked) = self.asked_now() {
            self.shaped = true;
            self.asked = asked;
            self.segment = Segment::new(self.level, asked.0, asked.1, asked.2);
        }
    }

    /// ⛔ The note starts. ⚠ From where it is — a retriggered voice rises from its own level, so
    /// it never jumps to zero first.
    pub fn trigger(&mut self) {
        self.release_scale = 1.0;
        self.held = true;
        self.enter(Stage::Delay);
    }

    /// ⛔ The note is let go, its release `scale` times as long. A one-shot envelope runs on.
    pub fn release(&mut self, scale: f64) {
        self.held = false;
        if self.stage == Stage::Idle {
            return;
        }
        self.release_scale = if scale.is_finite() {
            scale.clamp(0.25, 4.0)
        } else {
            1.0
        };
        if self.mode != EnvelopeMode::OneShot {
            self.enter(Stage::Release);
        }
    }

    /// Silent now.
    pub fn stop(&mut self) {
        self.held = false;
        self.enter(Stage::Idle);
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
            Stage::Sustain => self.level = self.sustain,
            Stage::Delay => {
                // ⚠ Entered lazily, so the first tick's times (read after the strike) decide
                // the delay and the attack; with no delay the attack's first step is this sample.
                if self.count < self.delay_samples {
                    self.count += 1.0;
                    return self.level;
                }
                self.enter(Stage::Attack);
                if self.stage == Stage::Attack {
                    return self.advance();
                }
            }
            Stage::Hold => {
                self.count += 1.0;
                if self.count >= self.hold_samples {
                    self.enter(Stage::Decay);
                }
            }
            Stage::Attack | Stage::Decay | Stage::Release if self.shaped => {
                self.level = self.segment.next(self.level);
                self.count += 1.0;
                if self.count >= self.segment.length {
                    self.level = self.segment.b;
                    self.finish();
                }
            }
            // ⛔ The classic laws, exactly as the core wrote them.
            Stage::Attack => {
                self.level += self.attack_step;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.finish();
                }
            }
            Stage::Decay => {
                self.level = (self.level - self.sustain) * self.decay_coefficient + self.sustain;
                if (self.level - self.sustain).abs() < 1e-6 {
                    self.level = self.sustain;
                    self.finish();
                }
            }
            Stage::Release => {
                self.level *= self.release_coefficient;
                if self.level < FLOOR {
                    self.level = 0.0;
                    self.finish();
                }
            }
        }
        self.level
    }

    /// A moving stage has arrived: on to the next.
    fn finish(&mut self) {
        match self.stage {
            Stage::Attack => self.enter(Stage::Hold),
            Stage::Decay => match self.mode {
                EnvelopeMode::Gated => self.enter(Stage::Sustain),
                EnvelopeMode::OneShot => self.enter(Stage::Release),
                EnvelopeMode::Looping => {
                    if self.held {
                        self.enter(Stage::Attack);
                    } else {
                        self.enter(Stage::Release);
                    }
                }
            },
            _ => self.enter(Stage::Idle),
        }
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

    fn times(attack: f64, hold: f64, decay: f64, sustain: f64, release: f64) -> EnvelopeTimes {
        EnvelopeTimes {
            attack,
            hold,
            decay,
            sustain,
            release,
            ..EnvelopeTimes::default()
        }
    }

    #[test]
    fn it_rises_holds_falls_to_sustain_and_releases_to_silence() {
        let times = times(0.01, 0.01, 0.1, 0.5, 0.2);
        let mut envelope = Envelope::default();
        envelope.set_times(&times, RATE);
        envelope.trigger();
        // Half way up after half the attack (a straight line).
        assert!((run(&mut envelope, 240) - 0.5).abs() < 0.01);
        assert!((run(&mut envelope, 240) - 1.0).abs() < 1e-9);
        // Held at the top.
        assert!((run(&mut envelope, 400) - 1.0).abs() < 1e-9);
        // ⛔ The core's own test, unchanged: at the default curves the decay falls 60 dB of its
        // way in its time (from 1 to 0.5005) and the release likewise, exactly as before.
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
    fn the_default_curves_are_the_classic_laws_bit_for_bit() {
        // ⛔ Back-compat: the core's envelope, re-run here by hand — a straight attack of
        // `1 / (attack × rate)` a sample, a decay `(l − s) c + s` done within a millionth, a
        // release `l c` done under −80 dB — sample for sample.
        let times = times(0.003, 0.002, 0.05, 0.3, 0.04);
        let mut envelope = Envelope::default();
        envelope.set_times(&times, RATE);
        envelope.trigger();
        let step = 1.0 / (0.003 * RATE);
        let decay = falling(0.05, RATE);
        let release = falling(0.04, RATE);
        let mut level = 0.0_f64;
        let mut stage = 0;
        let mut held = 0;
        for sample in 0..20_000 {
            if sample == 9_000 {
                envelope.release(1.0);
                envelope.set_times(&times, RATE);
                stage = 4;
            }
            match stage {
                0 => {
                    level += step;
                    if level >= 1.0 {
                        level = 1.0;
                        stage = 1;
                    }
                }
                1 => {
                    held += 1;
                    if held >= 96 {
                        stage = 2;
                    }
                }
                2 => {
                    level = (level - 0.3) * decay + 0.3;
                    if (level - 0.3).abs() < 1e-6 {
                        level = 0.3;
                        stage = 3;
                    }
                }
                3 => level = 0.3,
                _ => {
                    level *= release;
                    if level < 1e-4 {
                        level = 0.0;
                    }
                }
            }
            assert_eq!(
                envelope.advance().to_bits(),
                level.to_bits(),
                "sample {sample}"
            );
        }
        assert!(envelope.is_idle());
    }

    #[test]
    fn a_shaped_stage_lands_on_its_time() {
        // Any curve but the default: the decay from 1 to 0.5 in 4,800 samples, on its curve, and
        // at the sustain exactly when its time is up.
        let mut envelope = Envelope::default();
        envelope.set_times(
            &EnvelopeTimes {
                attack: 0.0,
                decay: 0.1,
                sustain: 0.5,
                decay_curve: 0.6,
                ..EnvelopeTimes::default()
            },
            RATE,
        );
        envelope.trigger();
        envelope.advance();
        let k = 0.6 * CURVE_RANGE;
        let half = run(&mut envelope, 2_400);
        let shaped = 1.0 - 0.5 * (1.0 - (-k / 2.0).exp()) / (1.0 - (-k).exp());
        assert!((half - shaped).abs() < 1e-9, "{half} {shaped}");
        assert_eq!(run(&mut envelope, 2_400), 0.5);
        assert_eq!(envelope.stage(), Stage::Sustain);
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

    #[test]
    fn every_curve_arrives_on_time_and_bends_the_way_it_says() {
        // From zero to one in 1,000 samples: straight is half way at half time; a positive
        // curve is past it, a negative short of it; each arrives at exactly 1 on time.
        let at_half = |curve: f64| {
            let mut envelope = Envelope::default();
            envelope.set_times(
                &EnvelopeTimes {
                    attack: 1_000.0 / RATE,
                    attack_curve: curve,
                    hold: 1.0,
                    ..EnvelopeTimes::default()
                },
                RATE,
            );
            envelope.trigger();
            let half = run(&mut envelope, 500);
            let end = run(&mut envelope, 500);
            // ⚠ A shaped stage lands exactly; the classic straight one (curve 0) to a rounding.
            assert!((end - 1.0).abs() < 1e-9, "{curve}: {end}");
            if curve != 0.0 {
                assert_eq!(end, 1.0, "{curve}");
            }
            half
        };
        assert!((at_half(0.0) - 0.5).abs() < 1e-9);
        assert!(at_half(0.6) > 0.8);
        assert!(at_half(-0.6) < 0.2);
    }

    #[test]
    fn a_time_moved_mid_stage_carries_on_without_a_jump() {
        let mut envelope = Envelope::default();
        let slow = EnvelopeTimes {
            attack: 0.2,
            attack_curve: 0.4,
            ..EnvelopeTimes::default()
        };
        envelope.set_times(&slow, RATE);
        envelope.trigger();
        let before = run(&mut envelope, 3_000);
        let fast = EnvelopeTimes {
            attack: 0.1,
            ..slow
        };
        envelope.set_times(&fast, RATE);
        let after = envelope.advance();
        assert!(after > before && after - before < 0.01, "{before} {after}");
        // ⚠ What was done stays done: 3,000 of 9,600 is 31.25 %, so the rest is 68.75 % of the
        // new 4,800 — 3,300 samples, the one above among them — and it lands exactly then.
        let almost = run(&mut envelope, 3_298);
        assert!(
            almost < 1.0 && envelope.stage() == Stage::Attack,
            "{almost}"
        );
        assert_eq!(envelope.advance(), 1.0);
        // Told the same again, it does not start over.
        let mut steady = Envelope::default();
        steady.set_times(&slow, RATE);
        steady.trigger();
        let mut reference = steady;
        for _ in 0..30 {
            steady.set_times(&slow, RATE);
            run(&mut steady, 32);
            run(&mut reference, 32);
        }
        assert_eq!(steady.level().to_bits(), reference.level().to_bits());
    }

    #[test]
    fn the_delay_waits_one_shot_runs_on_and_looping_loops() {
        let mut delayed = Envelope::default();
        delayed.set_times(
            &EnvelopeTimes {
                delay: 0.01,
                ..EnvelopeTimes::default()
            },
            RATE,
        );
        delayed.trigger();
        assert_eq!(run(&mut delayed, 470), 0.0);
        assert!(run(&mut delayed, 100) > 0.9);

        let once = EnvelopeTimes {
            attack: 0.001,
            decay: 0.01,
            sustain: 0.5,
            release: 0.01,
            mode: EnvelopeMode::OneShot,
            ..EnvelopeTimes::default()
        };
        let mut one_shot = Envelope::default();
        one_shot.set_times(&once, RATE);
        one_shot.trigger();
        // The key never comes up, and it still finishes: 48 samples up, the classic decay
        // within a millionth of half (about 912), the classic release under −80 dB (about 592).
        run(&mut one_shot, 2_000);
        assert!(one_shot.is_idle());
        // Let go early, it runs its decay anyway.
        let mut early = Envelope::default();
        early.set_times(&once, RATE);
        early.trigger();
        run(&mut early, 100);
        early.release(1.0);
        assert_eq!(early.stage(), Stage::Decay);

        let mut looping = Envelope::default();
        looping.set_times(
            &EnvelopeTimes {
                mode: EnvelopeMode::Looping,
                ..once
            },
            RATE,
        );
        looping.trigger();
        let mut rises = 0;
        let mut last = 0.0;
        let mut falling = false;
        for _ in 0..4_800 {
            let level = looping.advance();
            if falling && level > last {
                rises += 1;
            }
            falling = level < last;
            last = level;
        }
        // 4,800 samples of a 24-sample rise from half and a 912-sample classic decay: five loops.
        assert!(rises >= 4, "{rises}");
        looping.release(1.0);
        run(&mut looping, 1_000);
        assert!(looping.is_idle());
    }
}
