//! ⛔ **One envelope follower for every dynamics device**, with the detection
//! law named rather than assumed.
//!
//! ▶ **Why this is shared rather than written per device.** `Wavelyne Compressor`, `Wavelyne Bus Compressor`,
//! `Wavelyne Multiband`, `Wavelyne Gate`, `Wavelyne De-Esser`, `Wavelyne Limiter` and `Wavelyne Transient Shaper` all answer "how loud is it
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
/// does the gluing in `Wavelyne Bus Compressor`.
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

/// ⛔ **A sampler's four envelope controls, in seconds** — what `Wavelyne Sampler`,
/// `Wavelyne Multisampler` and `Wavelyne Drum Sampler` send with a strike.
///
/// ⚠ **Settings only, since TASK-380.** The runtime that played them here — an
/// exponential `Adsr` aimed past its target — is gone: the sampler pool runs
/// them as DAHDSR on the one envelope runtime, [`crate::contour`] (TASK-378),
/// because that one keeps its times (the old one's 10 ms attack reached full at
/// 17.9 ms, and a 100 ms one never did).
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
        // 1.0 would be asserting something no peak detector does. `Wavelyne Gate`'s own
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
    fn auto_release_is_faster_after_a_transient_than_after_a_passage() {
        // ⛔ `Wavelyne Bus Compressor`'s program dependence, as a property rather than a number:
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
