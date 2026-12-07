//! ADSR envelope with a linear attack and exponential decay/release, plus a
//! curve control. Fast enough to run one per voice per modulation slot.

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone)]
pub struct Adsr {
    stage: Stage,
    level: f32,
    sample_rate: f32,
    // times in seconds
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    // internal progress for the current stage (0..1)
    progress: f32,
    // ⚠ Per-sample steps, derived from the times and the rate whenever either
    // is set, rather than an `exp` per stage per sample for every voice (the RC
    // mark, 2026-11-12). The same expressions on the same inputs: bit-identical.
    attack_inc: f32,
    decay_coeff: f32,
    release_coeff: f32,
}

impl Adsr {
    pub fn new(sample_rate: f32) -> Self {
        let mut env = Adsr {
            stage: Stage::Idle,
            level: 0.0,
            sample_rate,
            attack: 0.005,
            decay: 0.2,
            sustain: 0.8,
            release: 0.3,
            progress: 0.0,
            attack_inc: 0.0,
            decay_coeff: 0.0,
            release_coeff: 0.0,
        };
        env.derive_steps();
        env
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
        self.derive_steps();
    }

    pub fn set_params(&mut self, attack: f32, decay: f32, sustain: f32, release: f32) {
        self.attack = attack.max(0.0002);
        self.decay = decay.max(0.0005);
        self.sustain = sustain.clamp(0.0, 1.0);
        self.release = release.max(0.0005);
        self.derive_steps();
    }

    fn derive_steps(&mut self) {
        self.attack_inc = 1.0 / (self.attack * self.sample_rate);
        self.decay_coeff = time_coeff(self.decay, self.sample_rate);
        self.release_coeff = time_coeff(self.release, self.sample_rate);
    }

    pub fn note_on(&mut self) {
        self.stage = Stage::Attack;
        self.progress = 0.0;
    }

    /// The key is still down: attack, decay or sustain, not released or idle.
    pub fn is_held(&self) -> bool {
        matches!(self.stage, Stage::Attack | Stage::Decay | Stage::Sustain)
    }

    /// Strike again from wherever the envelope is, for a note that takes over a
    /// voice still sounding: the attack climbs from the level it is at.
    ///
    /// ⛔ (B; Mike, 2026-11-15, his pick) [`Self::note_on`] starts the attack at
    /// silence, so a stolen voice or a legato note on a mono glide patch dropped
    /// to nothing at the strike: a click.
    pub fn note_on_from_level(&mut self) {
        self.stage = Stage::Attack;
        self.progress = self.level;
    }

    /// Silent and idle, as a new envelope is (D: `Voice::forget`).
    pub fn reset(&mut self) {
        self.stage = Stage::Idle;
        self.level = 0.0;
        self.progress = 0.0;
    }

    /// The level the last sample reached.
    pub fn level(&self) -> f32 {
        self.level
    }

    pub fn note_off(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
            self.progress = 0.0;
        }
    }

    pub fn is_active(&self) -> bool {
        self.stage != Stage::Idle
    }

    /// One sample of envelope output in [0,1].
    #[inline]
    pub fn process(&mut self) -> f32 {
        match self.stage {
            Stage::Idle => self.level = 0.0,
            Stage::Attack => {
                self.progress += self.attack_inc;
                self.level = self.progress;
                if self.progress >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                    self.progress = 0.0;
                }
            }
            Stage::Decay => {
                // Exponential approach toward sustain.
                self.level = self.sustain + (self.level - self.sustain) * self.decay_coeff;
                if (self.level - self.sustain).abs() < 1e-4 {
                    self.level = self.sustain;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => {
                self.level = self.sustain;
            }
            Stage::Release => {
                self.level *= self.release_coeff;
                if self.level < 1e-4 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }
}

/// Per-sample multiplier for an exponential segment that reaches ~99.9% of the
/// target in `time` seconds.
#[inline]
fn time_coeff(time: f32, sr: f32) -> f32 {
    // exp(-1 / (time * sr / 6.9)) : ~6.9 tau to fall below -60 dB.
    (-6.9 / (time * sr).max(1.0)).exp()
}
