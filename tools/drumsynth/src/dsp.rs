//! The per-sample DSP the synthesizer renders with and the drum machine's
//! sampler (PRD FR-144) plays with — one filter and one set of envelopes, so a
//! sound edited on a pad behaves as it was made.
//!
//! - [`Svf`] — a state-variable filter: low-, high- or band-pass, 12 dB per
//!   octave, with resonance.
//! - [`Ahdsr`] — the pad's amp (and filter) envelope: attack, hold, decay,
//!   sustain and release.
//! - [`Decay`] — a plain exponential decay, struck and left to die.
//!
//! ⛔ **Safe on the audio thread.** Each is a plain `Copy` struct; `tick` is a
//! handful of multiplies and adds — no allocation, no lock, no transcendental
//! function, and no subnormal numbers (a state that decays under 1e-30 is
//! zero). Every `tan`, `pow` and `exp` happens in `set` (or `new`), and
//! comes from the `libm` crate, never from std: the synthesizer renders with
//! these same types, and its output must be the same bits on Windows and Linux.
//!
//! Times are in seconds and rates in hertz, as `f32`. The decay conventions
//! are the studio's: a decay or release of `t` seconds falls by 60 dB in `t`.

/// −60 dB as a ratio: what a decay of `t` seconds falls to in `t` seconds.
const MINUS_60_DB: f32 = 0.001;

/// `0.001^(1 / samples)`: the per-sample factor that falls by 60 dB over
/// `samples`. Zero samples (or fewer) falls at once.
fn factor_60db(samples: f32) -> f32 {
    if samples <= 1.0 {
        0.0
    } else {
        libm::powf(MINUS_60_DB, 1.0 / samples)
    }
}

/// A value too small to hear (under 1e-30) as exact zero. A state left to
/// decay into silence would otherwise crawl through the subnormal numbers,
/// each operation on them a hundred times slower — on the audio thread a
/// stall, in a render minutes. (Exact and the same everywhere, unlike the
/// processor's own flush-to-zero mode.)
#[inline]
fn flush(x: f32) -> f32 {
    if x.abs() < 1e-30 {
        0.0
    } else {
        x
    }
}

/// Seconds as a whole number of samples at `rate` (never negative).
fn samples(seconds: f32, rate: f32) -> u32 {
    libm::roundf((seconds * rate).max(0.0)) as u32
}

/// What a [`Svf`] lets through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Low-pass: below the cutoff passes.
    #[default]
    Low,
    /// High-pass: above the cutoff passes.
    High,
    /// Band-pass, at unity gain at the cutoff (its width set by the resonance).
    Band,
}

/// A state-variable filter: the trapezoidal-integrated ("zero-delay feedback")
/// form, 12 dB per octave, stable however fast its cutoff and resonance move —
/// the sampler may sweep it every sample, the synthesizer glides it.
///
/// ```
/// use wavelyne_drumsynth::dsp::{Mode, Svf};
/// let mut lp = Svf::new(Mode::Low);
/// lp.set(1_000.0, 0.0, 48_000.0);
/// let y = lp.tick(1.0);
/// assert!(y > 0.0 && y < 1.0);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Svf {
    mode: Mode,
    /// The damping, `1 / Q`.
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    /// The two integrators' states.
    ic1: f32,
    ic2: f32,
}

impl Svf {
    /// The lowest damping (`1 / Q`) either setter allows: a Q of 25, a sharp
    /// peak that never self-oscillates.
    pub const MIN_DAMPING: f32 = 0.04;

    /// A filter of `mode` at 1 kHz with no resonance, at 48 kHz, its state
    /// silent. Call [`Svf::set`] before use.
    pub fn new(mode: Mode) -> Self {
        let mut f = Self {
            mode,
            k: 2.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            ic1: 0.0,
            ic2: 0.0,
        };
        f.set(1_000.0, 0.0, 48_000.0);
        f
    }

    /// The cutoff (Hz, kept between 1 Hz and 0.49 × `rate`) and the
    /// resonance, `0.0` (none: Q 0.5, no peak) to `1.0` (Q 25, a sharp peak);
    /// a resonance of about 0.29 is Butterworth's flat Q of 0.707. The state
    /// is kept, so a moving cutoff never clicks.
    pub fn set(&mut self, cutoff_hz: f32, resonance: f32, rate: f32) {
        let k = 2.0 - (2.0 - Self::MIN_DAMPING) * resonance.clamp(0.0, 1.0);
        self.coefficients(cutoff_hz, k, rate);
    }

    /// As [`Svf::set`], the resonance given as Q (0.5 none, 0.707
    /// Butterworth, at most 25).
    pub fn set_q(&mut self, cutoff_hz: f32, q: f32, rate: f32) {
        let k = (1.0 / q.max(1.0 / 2.0e3)).clamp(Self::MIN_DAMPING, 2.0e3);
        self.coefficients(cutoff_hz, k, rate);
    }

    fn coefficients(&mut self, cutoff_hz: f32, k: f32, rate: f32) {
        let cutoff = cutoff_hz.clamp(1.0, 0.49 * rate);
        let g = libm::tanf(core::f32::consts::PI * cutoff / rate);
        self.k = k;
        self.a1 = 1.0 / (1.0 + g * (g + k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    /// Which band it passes; the state is kept.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    /// Silence the state (a new voice).
    pub fn reset(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }

    /// One sample in, one out.
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = flush(2.0 * v1 - self.ic1);
        self.ic2 = flush(2.0 * v2 - self.ic2);
        match self.mode {
            Mode::Low => v2,
            Mode::High => x - self.k * v1 - v2,
            Mode::Band => self.k * v1,
        }
    }
}

/// Where an [`Ahdsr`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    /// Silent, waiting for a gate.
    Idle,
    /// Rising in a straight line to 1 (from wherever it was: a retrigger never jumps).
    Attack,
    /// Held at 1.
    Hold,
    /// Falling exponentially to the sustain level.
    Decay,
    /// At the sustain level until the gate closes (a sustain of 0 goes idle).
    Sustain,
    /// Falling exponentially to silence.
    Release,
}

/// The pad's envelope (PRD FR-144): **attack** (a straight rise to 1),
/// **hold** (at 1), **decay** (an exponential fall to the sustain level),
/// **sustain** (0 to 1, held while the gate is open) and **release** (an
/// exponential fall to silence once the gate closes).
///
/// The stage boundaries are exact: the attack reaches 1 on its last sample,
/// the decay lands on the sustain level after its time (the curve is then
/// within 60 dB of it, and snaps), and the release lands on 0 after its time.
/// A sustain of 0 makes it a one-shot: it goes idle when the decay ends.
#[derive(Clone, Copy, Debug)]
pub struct Ahdsr {
    attack: u32,
    hold: u32,
    decay: u32,
    decay_factor: f32,
    sustain: f32,
    release: u32,
    release_factor: f32,
    stage: Stage,
    level: f32,
    /// Where the attack started (its retrigger level).
    from: f32,
    /// Samples into the current stage.
    count: u32,
}

impl Ahdsr {
    /// An idle envelope: 1 ms attack, no hold, 200 ms decay, sustain 0,
    /// 100 ms release, at `rate`.
    pub fn new(rate: f32) -> Self {
        let mut e = Self {
            attack: 0,
            hold: 0,
            decay: 0,
            decay_factor: 0.0,
            sustain: 0.0,
            release: 0,
            release_factor: 0.0,
            stage: Stage::Idle,
            level: 0.0,
            from: 0.0,
            count: 0,
        };
        e.set(0.001, 0.0, 0.2, 0.0, 0.1, rate);
        e
    }

    /// The stage times (seconds) and the sustain level (0 to 1), at `rate`.
    /// A sounding envelope carries on from its level with the new times.
    pub fn set(
        &mut self,
        attack: f32,
        hold: f32,
        decay: f32,
        sustain: f32,
        release: f32,
        rate: f32,
    ) {
        self.attack = samples(attack, rate);
        self.hold = samples(hold, rate);
        self.decay = samples(decay, rate);
        self.decay_factor = factor_60db(self.decay as f32);
        self.sustain = sustain.clamp(0.0, 1.0);
        self.release = samples(release, rate);
        self.release_factor = factor_60db(self.release as f32);
    }

    /// Open the gate (a hit: the attack starts from the current level) or
    /// close it (the release starts from the current level).
    pub fn gate(&mut self, on: bool) {
        self.count = 0;
        if on {
            self.from = self.level;
            self.stage = Stage::Attack;
        } else if self.stage != Stage::Idle {
            self.stage = Stage::Release;
        }
    }

    /// Silent and idle at once (a voice stolen or reset).
    pub fn reset(&mut self) {
        self.stage = Stage::Idle;
        self.level = 0.0;
        self.count = 0;
    }

    /// The level now (what the last [`Ahdsr::tick`] returned).
    pub fn level(&self) -> f32 {
        self.level
    }

    /// The stage now.
    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// Whether it has finished (silent until the next gate).
    pub fn is_idle(&self) -> bool {
        self.stage == Stage::Idle
    }

    /// Advance one sample; the new level.
    #[inline]
    pub fn tick(&mut self) -> f32 {
        match self.stage {
            Stage::Idle => self.level = 0.0,
            Stage::Attack => {
                self.count += 1;
                if self.count >= self.attack {
                    self.level = 1.0;
                    self.enter(Stage::Hold);
                } else {
                    let t = self.count as f32 / self.attack as f32;
                    self.level = self.from + (1.0 - self.from) * t;
                }
            }
            Stage::Hold => {
                self.level = 1.0;
                self.count += 1;
                if self.count >= self.hold {
                    self.enter(Stage::Decay);
                }
            }
            Stage::Decay => {
                self.count += 1;
                if self.count >= self.decay {
                    self.level = self.sustain;
                    self.enter(Stage::Sustain);
                } else {
                    self.level = self.sustain + (self.level - self.sustain) * self.decay_factor;
                }
            }
            Stage::Sustain => {
                self.level = self.sustain;
                if self.sustain <= 0.0 {
                    self.stage = Stage::Idle;
                }
            }
            Stage::Release => {
                self.count += 1;
                if self.count >= self.release {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                } else {
                    self.level *= self.release_factor;
                }
            }
        }
        self.level
    }

    /// Move to `stage`, skipping any of zero length.
    fn enter(&mut self, stage: Stage) {
        self.count = 0;
        self.stage = stage;
        if stage == Stage::Hold && self.hold == 0 {
            self.enter(Stage::Decay);
        } else if stage == Stage::Decay && self.decay == 0 {
            self.level = self.sustain;
            self.stage = Stage::Sustain;
        }
        if self.stage == Stage::Sustain && self.sustain <= 0.0 {
            self.stage = Stage::Idle;
        }
    }
}

/// A plain exponential decay: struck to a level, it falls by 60 dB in its
/// time and on towards silence — never snapping, so a long tail stays smooth.
#[derive(Clone, Copy, Debug)]
pub struct Decay {
    level: f32,
    factor: f32,
}

impl Decay {
    /// Silent, set to fall by 60 dB in `t60` seconds at `rate` once struck.
    pub fn new(t60: f32, rate: f32) -> Self {
        Self {
            level: 0.0,
            factor: factor_60db(t60 * rate),
        }
    }

    /// A new time; the level carries on.
    pub fn set(&mut self, t60: f32, rate: f32) {
        self.factor = factor_60db(t60 * rate);
    }

    /// Strike it: the next [`Decay::tick`] returns `level`.
    pub fn strike(&mut self, level: f32) {
        self.level = level;
    }

    /// The level now, then fall one sample.
    #[inline]
    pub fn tick(&mut self) -> f32 {
        let y = self.level;
        self.level = flush(self.level * self.factor);
        y
    }
}
