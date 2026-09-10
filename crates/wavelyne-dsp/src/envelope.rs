//! ⛔ **One envelope follower for every dynamics device**, with the detection
//! law named rather than assumed.
//!
//! ▶ **Why this is shared rather than written per device.** `Vise`, `Weld`,
//! `Strata`, `Parry`, `Quench`, `Ceiling` and `Peen` all answer "how loud is it
//! right now", and seven independent answers is seven devices that disagree
//! about the same signal — which a producer discovers by A/B-ing two of them on
//! one source and finding the meters do not match.
//!
//! ⚠ **Attack and release are the time to 63 %, not to 100 %.** Every panel in
//! this product means the same thing by "10 ms attack", and it is the one-pole
//! time constant. A device that meant 90 % would read 2.3× faster than its
//! neighbour at the same setting.

use crate::filter::OnePole;

/// How the detector measures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Detection {
    /// Instantaneous magnitude. ⚠ Catches every transient and is what a limiter
    /// must use, because an inter-sample peak it missed is a clip.
    #[default]
    Peak,
    /// Root mean square over the attack window. ⚠ What a bus compressor wants:
    /// it tracks perceived level and ignores the single sample that a snare
    /// happens to peak on.
    Rms,
    /// The larger of the two, which is neither and is what most producers
    /// actually want: RMS body with peak safety.
    Hybrid,
}

/// ⛔ **A detector with separate attack and release**, in the device's own units.
#[derive(Clone, Copy, Debug)]
pub struct Follower {
    /// What it measures.
    detection: Detection,
    /// The rising pole.
    attack: OnePole,
    /// The falling pole.
    release: OnePole,
    /// The squared-signal pole, for the RMS path.
    mean_square: OnePole,
    /// The current envelope, in linear amplitude.
    value: f64,
}

impl Follower {
    /// A follower with times in seconds.
    #[must_use]
    pub fn new(detection: Detection, attack_s: f64, release_s: f64, sample_rate: f64) -> Self {
        Self {
            detection,
            attack: OnePole::from_time(attack_s, sample_rate),
            release: OnePole::from_time(release_s, sample_rate),
            // ⚠ The RMS window is tied to the attack rather than being a third
            // control: a producer setting a 30 ms attack means "average over
            // about 30 ms", and two knobs that must agree is one knob.
            mean_square: OnePole::from_time(attack_s.max(0.001), sample_rate),
            value: 0.0,
        }
    }

    /// Change the times without emptying the envelope.
    pub fn set_times(&mut self, attack_s: f64, release_s: f64, sample_rate: f64) {
        self.attack.set_time(attack_s, sample_rate);
        self.release.set_time(release_s, sample_rate);
        self.mean_square.set_time(attack_s.max(0.001), sample_rate);
    }

    /// Change the law.
    pub fn set_detection(&mut self, detection: Detection) {
        self.detection = detection;
    }

    /// Empty it.
    pub fn reset(&mut self) {
        self.attack.reset();
        self.release.reset();
        self.mean_square.reset();
        self.value = 0.0;
    }

    /// What it is reading, in linear amplitude.
    #[must_use]
    pub const fn value(&self) -> f64 {
        self.value
    }

    /// One sample in, the envelope out.
    ///
    /// ⚠ **Two poles sharing one state, not two independent followers.** The
    /// branch picks which pole moves the *same* value, which is what makes a
    /// release start from wherever the attack got to instead of from a second
    /// filter's idea of it.
    pub fn process(&mut self, input: f64) -> f64 {
        let magnitude = match self.detection {
            Detection::Peak => input.abs(),
            Detection::Rms => self.mean_square.process(input * input).max(0.0).sqrt(),
            Detection::Hybrid => {
                let rms = self.mean_square.process(input * input).max(0.0).sqrt();
                rms.max(input.abs())
            }
        };
        if magnitude > self.value {
            self.attack.prime(self.value);
            self.value = self.attack.process(magnitude);
        } else {
            self.release.prime(self.value);
            self.value = self.release.process(magnitude);
        }
        self.value
    }
}

/// ⛔ **A dual-capacitor release network** — the program-dependent release that
/// does the gluing in `Weld`.
///
/// ▶ **The mechanism, stated because it is what makes the device not a
/// rename.** Two release constants run in parallel from one detector; their
/// *ratio* decides how much of the fast one is in play. A short burst releases
/// on the fast constant and a sustained passage releases on the slow one, with
/// no knob asking the producer which is happening.
#[derive(Clone, Copy, Debug)]
pub struct AutoRelease {
    /// The fast stage.
    fast: OnePole,
    /// The slow stage.
    slow: OnePole,
    /// The last blended value.
    value: f64,
}

impl AutoRelease {
    /// A network with the two constants, in seconds.
    #[must_use]
    pub fn new(fast_s: f64, slow_s: f64, sample_rate: f64) -> Self {
        Self {
            fast: OnePole::from_time(fast_s, sample_rate),
            slow: OnePole::from_time(slow_s, sample_rate),
            value: 0.0,
        }
    }

    /// Empty it.
    pub fn reset(&mut self) {
        self.fast.reset();
        self.slow.reset();
        self.value = 0.0;
    }

    /// One sample of gain reduction in, the released value out.
    pub fn process(&mut self, target: f64) -> f64 {
        let fast = self.fast.process(target);
        let slow = self.slow.process(target);
        // ⚠ The blend is by how far apart the two stages have drifted: a long
        // passage drives them together and the slow one wins, a transient
        // separates them and the fast one does.
        let separation = (fast - slow).abs().min(1.0);
        self.value = separation.mul_add(fast - slow, slow);
        self.value
    }

    /// What it is holding.
    #[must_use]
    pub const fn value(&self) -> f64 {
        self.value
    }
}

/// A four-stage envelope, in seconds, for every voice in every instrument.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdsrSettings {
    /// Time to full.
    pub attack_s: f64,
    /// Time from full to the sustain level.
    pub decay_s: f64,
    /// Held level, `0.0 ..= 1.0`.
    pub sustain: f64,
    /// Time from the sustain level to silence.
    pub release_s: f64,
}

impl Default for AdsrSettings {
    fn default() -> Self {
        Self {
            attack_s: 0.001,
            decay_s: 0.100,
            sustain: 0.8,
            release_s: 0.150,
        }
    }
}

/// Which segment an [`Adsr`] is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// Not sounding.
    #[default]
    Idle,
    /// Rising.
    Attack,
    /// Falling to sustain.
    Decay,
    /// Held.
    Sustain,
    /// Falling to silence.
    Release,
}

/// ⛔ **An ADSR that cannot click**, because release always starts from wherever
/// the envelope actually was.
///
/// ⚠ **Exponential segments with an overshoot target, not linear ramps.** A
/// linear attack sounds like a click at short settings and a linear release
/// leaves an audible corner. The overshoot is what makes an exponential
/// approach *arrive* rather than asymptote — a segment aiming at 1.0 would
/// never reach it and the envelope would never advance.
#[derive(Clone, Copy, Debug, Default)]
pub struct Adsr {
    /// Where it is.
    stage: Stage,
    /// The current level.
    level: f64,
    /// The settings, in per-sample coefficients.
    attack_coefficient: f64,
    /// Decay coefficient.
    decay_coefficient: f64,
    /// Release coefficient.
    release_coefficient: f64,
    /// The sustain level.
    sustain: f64,
}

/// How far past its target an exponential segment aims.
///
/// ⚠ 0.2 is about a 1.6 % overshoot budget, which reaches the target in roughly
/// the stated time and is inaudible. A smaller value makes the stated time a
/// lie; a larger one makes the segment audibly abrupt at its end.
const OVERSHOOT: f64 = 0.2;

impl Adsr {
    /// An envelope with these settings at this rate.
    #[must_use]
    pub fn new(settings: AdsrSettings, sample_rate: f64) -> Self {
        let mut adsr = Self::default();
        adsr.set(settings, sample_rate);
        adsr
    }

    /// Change the settings. ⚠ Takes effect on the next sample of the segment
    /// currently running, so a knob move during a long release is heard.
    pub fn set(&mut self, settings: AdsrSettings, sample_rate: f64) {
        self.attack_coefficient = coefficient(settings.attack_s, sample_rate);
        self.decay_coefficient = coefficient(settings.decay_s, sample_rate);
        self.release_coefficient = coefficient(settings.release_s, sample_rate);
        self.sustain = settings.sustain.clamp(0.0, 1.0);
    }

    /// Start.
    pub fn note_on(&mut self) {
        self.stage = Stage::Attack;
    }

    /// Let go.
    pub fn note_off(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
        }
    }

    /// Cut it dead. ⚠ For a voice being stolen, where the caller applies its own
    /// short fade — not for a note ending.
    pub fn kill(&mut self) {
        self.stage = Stage::Idle;
        self.level = 0.0;
    }

    /// Whether it is still making sound.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.stage != Stage::Idle
    }

    /// Which segment.
    #[must_use]
    pub const fn stage(&self) -> Stage {
        self.stage
    }

    /// The level right now.
    #[must_use]
    pub const fn level(&self) -> f64 {
        self.level
    }

    /// One sample.
    pub fn process(&mut self) -> f64 {
        match self.stage {
            Stage::Idle => self.level = 0.0,
            Stage::Attack => {
                let target = 1.0 + OVERSHOOT;
                self.level = self.attack_coefficient.mul_add(self.level - target, target);
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                let target = self.sustain - OVERSHOOT;
                self.level = self.decay_coefficient.mul_add(self.level - target, target);
                if self.level <= self.sustain {
                    self.level = self.sustain;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.level = self.sustain,
            Stage::Release => {
                let target = -OVERSHOOT;
                self.level = self
                    .release_coefficient
                    .mul_add(self.level - target, target);
                if self.level <= 0.0 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }
}

/// The per-sample coefficient for a segment of `seconds`.
///
/// ⚠ Zero seconds is an instant segment, not a division by zero.
fn coefficient(seconds: f64, sample_rate: f64) -> f64 {
    if seconds <= 0.0 {
        0.0
    } else {
        (-1.0 / (seconds * sample_rate)).exp()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    #[test]
    fn a_peak_follower_reaches_63_percent_in_its_attack() {
        let mut follower = Follower::new(Detection::Peak, 0.010, 0.100, RATE);
        for _ in 0..(0.010 * RATE) as usize {
            follower.process(1.0);
        }
        assert!(
            (follower.value() - 0.632).abs() < 0.02,
            "after one attack constant: {}",
            follower.value()
        );
    }

    #[test]
    fn rms_reads_the_body_and_peak_reads_the_spike() {
        // ⚠ A sine of amplitude 1 has an RMS of 0.707 and a peak of 1.0. A
        // detector that answered the same for both would not be two laws.
        // ⚠ 50 µs attack, not 1 ms. A 1 ms peak detector genuinely cannot
        // track a 200 Hz sine — the waveform reaches its crest in 1.25 ms and
        // the follower gets about 58 % of the way there — so asserting it reads
        // 1.0 would be asserting something no peak detector does. `Parry`'s own
        // gate is 90 % of gain in 20 µs, and this is that class of setting.
        let mut peak = Follower::new(Detection::Peak, 0.000_05, 0.001, RATE);
        let mut rms = Follower::new(Detection::Rms, 0.050, 0.050, RATE);
        // ⚠ The peak follower is sampled at its MAXIMUM, not at the last
        // sample. With a 1 ms release on a 200 Hz sine it is halfway down the
        // rectified waveform whenever the loop happens to stop, and asserting
        // on the final value tests where the loop ended rather than what the
        // detector does.
        let mut peak_high = 0.0_f64;
        for n in 0..(RATE as usize) {
            #[allow(clippy::cast_precision_loss)]
            let sample = (core::f64::consts::TAU * 200.0 * n as f64 / RATE).sin();
            peak_high = peak_high.max(peak.process(sample));
            rms.process(sample);
        }
        assert!(
            (rms.value() - core::f64::consts::FRAC_1_SQRT_2).abs() < 0.02,
            "{}",
            rms.value()
        );
        assert!(peak_high > 0.95, "{peak_high}");
    }

    #[test]
    fn hybrid_is_never_below_either_law() {
        let mut hybrid = Follower::new(Detection::Hybrid, 0.020, 0.100, RATE);
        let mut rms = Follower::new(Detection::Rms, 0.020, 0.100, RATE);
        for n in 0..(RATE as usize / 2) {
            #[allow(clippy::cast_precision_loss)]
            let sample = (core::f64::consts::TAU * 300.0 * n as f64 / RATE).sin();
            let both = hybrid.process(sample);
            let only = rms.process(sample);
            assert!(both >= only - 1e-9, "{both} < {only}");
        }
    }

    #[test]
    fn a_follower_releases_from_where_it_got_to() {
        // ⛔ The bug two independent one-poles would have: the release starts
        // from its own state rather than from the attack's, so the envelope
        // jumps at the turn.
        let mut follower = Follower::new(Detection::Peak, 0.005, 0.200, RATE);
        for _ in 0..240 {
            follower.process(0.5);
        }
        let at_turn = follower.value();
        let first_release = follower.process(0.0);
        assert!(
            (at_turn - first_release).abs() < 0.001,
            "jumped from {at_turn} to {first_release}"
        );
    }

    #[test]
    fn an_adsr_runs_every_segment_and_ends_idle() {
        let mut adsr = Adsr::new(
            AdsrSettings {
                attack_s: 0.005,
                decay_s: 0.020,
                sustain: 0.5,
                release_s: 0.030,
            },
            RATE,
        );
        adsr.note_on();
        let mut seen_decay = false;
        let mut seen_sustain = false;
        for _ in 0..(0.100 * RATE) as usize {
            adsr.process();
            seen_decay |= adsr.stage() == Stage::Decay;
            seen_sustain |= adsr.stage() == Stage::Sustain;
        }
        assert!(seen_decay && seen_sustain);
        assert!((adsr.level() - 0.5).abs() < 1e-6);
        adsr.note_off();
        for _ in 0..(0.200 * RATE) as usize {
            adsr.process();
        }
        assert_eq!(adsr.stage(), Stage::Idle);
        assert_eq!(adsr.level(), 0.0);
        assert!(!adsr.is_active());
    }

    #[test]
    fn an_adsr_released_mid_attack_starts_from_where_it_was() {
        let mut adsr = Adsr::new(AdsrSettings::default(), RATE);
        adsr.note_on();
        for _ in 0..24 {
            adsr.process();
        }
        let at_release = adsr.level();
        adsr.note_off();
        let first = adsr.process();
        assert!(
            first < at_release && first > at_release * 0.9,
            "{at_release} -> {first}"
        );
    }

    #[test]
    fn a_zero_length_segment_does_not_divide_by_zero() {
        let mut adsr = Adsr::new(
            AdsrSettings {
                attack_s: 0.0,
                decay_s: 0.0,
                sustain: 1.0,
                release_s: 0.0,
            },
            RATE,
        );
        adsr.note_on();
        for _ in 0..16 {
            assert!(adsr.process().is_finite());
        }
    }

    #[test]
    fn auto_release_is_faster_after_a_transient_than_after_a_passage() {
        // ⛔ `Weld`'s program dependence, as a property rather than a number:
        // a burst must release faster than a sustained passage does.
        let settle = |input: &[f64]| {
            let mut network = AutoRelease::new(0.100, 1.200, RATE);
            for value in input {
                network.process(*value);
            }
            let start = network.value();
            let mut samples = 0;
            while network.value() > start * 0.37 && samples < RATE as usize * 4 {
                network.process(0.0);
                samples += 1;
            }
            samples
        };
        let burst: Vec<f64> = core::iter::repeat_n(1.0, (0.020 * RATE) as usize).collect();
        let passage: Vec<f64> = core::iter::repeat_n(1.0, (3.0 * RATE) as usize).collect();
        assert!(
            settle(&burst) < settle(&passage),
            "a burst released no faster than a passage"
        );
    }
}
