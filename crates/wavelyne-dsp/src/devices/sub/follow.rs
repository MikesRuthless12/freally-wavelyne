//! ⛔⛔ **SUB 1 — THE TRACKING SUB** (TASK-605; PRD FR-195; `build-prompts-guide.md` § F-41).
//!
//! A sine at the source's own fundamental. **Track** follows the fundamental the studio's one
//! YIN hears in the detector's range (`wavelyne_studio::lowend::PitchTracker` — ⛔ never a
//! second pitch tracker); **Fixed** holds a frequency (or note) of the producer's choosing, a
//! static tone locked for tuning. Either way its level follows the detector's around the sine's
//! own pitch — a state-variable band-pass there (Q 0.7, two octaves wide) read by the low-end
//! core's identity `√(band² − low·high)`, the band's amplitude with no rectifier ripple at any
//! frequency — rising by **Attack** and falling by **Decay**: long for an 808. ⚠ Not the IIR Hilbert
//! pair: it holds 90° only from 0.005 of the rate, 240 Hz at 48 kHz — over the whole low end it
//! would ripple.
//!
//! ## ⛔ Align
//!
//! Generated at the right pitch but the wrong phase, a sub can cancel the fundamental it was meant
//! to reinforce. Align measures the source's fundamental against the sine — a quadrature detector
//! at the sine's own frequency, `z = LP{x·e^(−iφ)}`, whose angle is the source's phase less the
//! sine's — and turns the sine by it, so the sum reinforces at every phase
//! (`aligned_the_sum_never_falls_below_the_source`). ⚠ Measured on the source itself, not the
//! detector: the detector's filters turn the fundamental's phase, and the sub is summed with the
//! source.
//!
//! ## ⛔ When there is no pitch
//!
//! It holds its last pitch while its level falls by Decay, and stays silent until a pitch is heard
//! again. ⛔ It never guesses.

use std::f64::consts::TAU;

use wavelyne_studio::lowend::{flush, PitchTracker, Svf, PITCH_HIGH_HZ, PITCH_LOW_HZ};

use super::wrapped;

/// YIN's confidence under which a reading is not a pitch.
const CONFIDENT: f32 = 0.5;
/// Align's turn glides this fast, seconds.
const ALIGN_GLIDE_S: f64 = 0.01;
/// The quadrature detector averages this many of the sine's periods.
const ALIGN_PERIODS: f64 = 2.0;
/// The level's band-pass Q: two octaves, so a kick a little off the sine's pitch still drives it.
const LEVEL_Q: f64 = 0.7;
/// The coefficients that follow the pitch are worked out once every this many samples.
const CONTROL_EVERY: usize = 16;

/// How Sub 1 chooses its pitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The source's fundamental.
    Track,
    /// A frequency of the producer's choosing.
    Fixed,
}

/// ⛔ **Sub 1.**
#[derive(Clone, Debug)]
pub(crate) struct Follow {
    rate: f64,
    tracker: PitchTracker,
    /// The level's band-pass, tuned to the sine.
    around: Svf,
    mode: Mode,
    fixed_hz: f64,
    align: bool,
    /// The sine's frequency now, and what it glides to — each with its natural log, which the
    /// glide runs in.
    hz: f64,
    target_hz: f64,
    log_hz: f64,
    log_target: f64,
    /// Whether a pitch is heard now (Track) — Fixed is always voiced.
    voiced: bool,
    /// The sine's phase, in turns.
    phase: f64,
    /// The level it plays at now.
    level: f64,
    /// The quadrature detector.
    z_re: f64,
    z_im: f64,
    /// Align's turn, radians, and where it is going.
    theta: f64,
    /// The poles: attack (⚠ the pitch's glide too) and decay, from the controls; Align's glide,
    /// from the rate; the detector's average, from the pitch now.
    attack_pole: f64,
    decay_pole: f64,
    align_pole: f64,
    z_pole: f64,
    until_control: usize,
}

/// `seconds` as a one-pole's coefficient at `rate` (0 for an instant). ⚠ Only the coefficient:
/// not `crate::filter::OnePole`, because the level follows by two poles in turn (Attack rising,
/// Decay falling) and Align's detector flushes at the low-end core's floor, not the filter's.
fn pole(seconds: f64, rate: f64) -> f64 {
    if seconds <= 0.0 {
        0.0
    } else {
        (-1.0 / (seconds * rate)).exp()
    }
}

impl Follow {
    /// ⚠ Allocates (the tracker's frame): off the audio thread.
    pub(crate) fn new(rate: f64) -> Self {
        let mut follow = Self {
            rate,
            tracker: PitchTracker::new(rate),
            around: Svf::default(),
            mode: Mode::Track,
            fixed_hz: 45.0,
            align: true,
            hz: 45.0,
            target_hz: 45.0,
            log_hz: 45f64.ln(),
            log_target: 45f64.ln(),
            voiced: false,
            phase: 0.0,
            level: 0.0,
            z_re: 0.0,
            z_im: 0.0,
            theta: 0.0,
            attack_pole: 0.0,
            decay_pole: 0.0,
            align_pole: pole(ALIGN_GLIDE_S, rate),
            z_pole: 0.0,
            until_control: 0,
        };
        follow.set(Mode::Track, 45.0, 1.0, 400.0, true);
        follow.control();
        follow
    }

    /// Its controls. ⚠ Arithmetic only: a knob turned on the audio thread allocates nothing.
    pub(crate) fn set(
        &mut self,
        mode: Mode,
        fixed_hz: f64,
        attack_ms: f64,
        decay_ms: f64,
        align: bool,
    ) {
        self.mode = mode;
        self.fixed_hz = fixed_hz.clamp(10.0, 1_000.0);
        // ⚠ The pitch glides by Attack too: Attack is how quickly it follows the source.
        self.attack_pole = pole((attack_ms * 0.001).max(0.0), self.rate);
        self.decay_pole = pole((decay_ms * 0.001).max(0.001), self.rate);
        self.align = align;
        self.until_control = 0;
    }

    /// ⛔ Straight to its controls: the pitch where it is set, the turn where it goes.
    pub(crate) fn settle(&mut self) {
        if self.mode == Mode::Fixed {
            self.hz = self.fixed_hz;
            self.log_hz = self.fixed_hz.ln();
            self.aim(self.fixed_hz);
        }
        self.control();
    }

    /// The glide aimed at `hz`. ⚠ Its log is taken only when the aim moves, never a sample.
    fn aim(&mut self, hz: f64) {
        if hz != self.target_hz {
            self.target_hz = hz;
            self.log_target = hz.ln();
        }
    }

    /// The coefficients that follow the pitch now: the detector's average and the level's
    /// band-pass. (The controls' own poles are worked out where the controls are set.)
    fn control(&mut self) {
        self.z_pole = pole(ALIGN_PERIODS / self.hz.max(1.0), self.rate);
        self.around.tune(self.hz, LEVEL_Q, self.rate);
    }

    /// ⛔⛔ **One sample.** `detector` is the source through the detector's range; `source` the
    /// source itself, which Align measures. Returns the sine at its level (unity gain).
    #[inline]
    pub(crate) fn tick(&mut self, detector: f64, source: f64) -> f64 {
        if self.until_control == 0 {
            self.control();
            self.until_control = CONTROL_EVERY;
        }
        self.until_control -= 1;
        let detector = if detector.is_finite() { detector } else { 0.0 };
        let source = if source.is_finite() { source } else { 0.0 };

        match self.mode {
            Mode::Track => {
                self.tracker.tick(detector);
                match self.tracker.pitch() {
                    // ⚠ The tracker's own range: under it or over it is no pitch.
                    Some((hz, confidence))
                        if confidence >= CONFIDENT
                            && (PITCH_LOW_HZ..=PITCH_HIGH_HZ).contains(&hz) =>
                    {
                        self.aim(f64::from(hz));
                        self.voiced = true;
                    }
                    // ⛔ No pitch: the last is held, and the level falls. It never guesses.
                    _ => self.voiced = false,
                }
            }
            Mode::Fixed => {
                self.aim(self.fixed_hz);
                self.voiced = true;
            }
        }
        // The pitch glides in octaves, so a fall and a rise of one interval take one time.
        self.log_hz = self
            .attack_pole
            .mul_add(self.log_hz - self.log_target, self.log_target);
        self.hz = self.log_hz.exp();

        let k = self.around.k();
        let amplitude = self.around.tick(detector).amplitude(k);
        let target = if self.voiced { amplitude } else { 0.0 };
        let p = if target > self.level {
            self.attack_pole
        } else {
            self.decay_pole
        };
        self.level = flush(p.mul_add(self.level - target, target));

        // ⛔ Align: the source's fundamental against the sine.
        let angle = TAU * self.phase;
        let (sin, cos) = angle.sin_cos();
        self.z_re = flush(self.z_pole.mul_add(self.z_re - source * cos, source * cos));
        self.z_im = flush(self.z_pole.mul_add(self.z_im + source * sin, -source * sin));
        let aim = if self.align && (self.z_re != 0.0 || self.z_im != 0.0) {
            self.z_im.atan2(self.z_re)
        } else {
            0.0
        };
        self.theta = wrapped(self.theta + (1.0 - self.align_pole) * wrapped(aim - self.theta));

        self.phase = (self.phase + self.hz / self.rate).fract();
        self.level * (angle + self.theta).cos()
    }

    /// The pitch it plays now, Hz, and whether a pitch is heard.
    pub(crate) const fn pitch(&self) -> (f64, bool) {
        (self.hz, self.voiced)
    }

    /// The level it plays at now (unity gain).
    pub(crate) const fn level(&self) -> f64 {
        self.level
    }

    /// Silence, as new; the pitch kept.
    pub(crate) fn reset(&mut self) {
        self.tracker.reset();
        self.around.reset();
        self.voiced = false;
        self.phase = 0.0;
        self.level = 0.0;
        self.z_re = 0.0;
        self.z_im = 0.0;
        self.theta = 0.0;
        self.until_control = 0;
    }
}
