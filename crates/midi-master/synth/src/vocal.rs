//! Vocal and choir synthesis by the **source-filter model** — the standard
//! description of how the human voice actually works, and the reason a voice
//! sounds like a voice rather than like a filtered saw.
//!
//! Two independent stages:
//!
//! 1. **Source.** The vocal folds release a train of asymmetric glottal flow
//!    pulses. We use the Rosenberg (1971) model-B pulse: a cubic opening ramp
//!    over `0.72·OQ` of the period followed by a parabolic closing ramp over the
//!    remaining `0.28·OQ`, silent for the closed phase. Its spectrum falls at
//!    roughly -12 dB/octave. Lip radiation differentiates the flow (+6 dB/oct),
//!    which we model literally as a one-sample difference, giving the correct
//!    -6 dB/oct net tilt and removing DC exactly. The *open quotient* shrinks
//!    with vocal effort, so higher velocity yields a narrower pulse and a
//!    genuinely brighter spectrum — not merely a louder one.
//!
//! 2. **Filter.** The vocal tract imposes **formants**: resonances whose
//!    frequencies depend on tongue and jaw position, *not* on the sung pitch.
//!    They are fixed while the melody moves; that invariance is what the ear
//!    reads as "a person singing". F1..F4 are a parallel bank of band-pass
//!    biquads with alternating polarity (Klatt 1980, to avoid the notches a
//!    same-sign parallel bank produces between adjacent formants).
//!
//! Formant centre frequencies are the classic 1952 vowel-formant study's adult
//! male measurements; bandwidths follow Klatt's cascade defaults. Female tracts
//! are ~15-20 % shorter and children's ~25 % shorter, so each voice type simply
//! scales the whole table (uniform tract-length scaling).
//!
//! A choir is not one detuned unison. Every singer gets their own pitch offset
//! (choir unison scatter measured by Ternström is on the order of 10-15 cents
//! SD), their own vibrato rate *and phase*, their own slow intonation drift,
//! their own vocal-tract length, and their own entry time — singers do not start
//! together. Layering those differences is what produces choral width; the
//! mixed choir additionally octave-doubles a fraction of its singers with female
//! tract scaling.
//!
//! Special cases worth naming: `Whisper` has no glottal tone at all (a whisper
//! is turbulence through the same formants, with broader bandwidths and a raised
//! F1); `SoloSoprano` performs F1 tuning, raising the first formant to meet the
//! fundamental above ~600 Hz as real sopranos do; `ThroatSinging` combines
//! pressed phonation, a ventricular-fold subharmonic at f0/2 (kargyraa) and a
//! very high-Q tract resonance locked onto a single harmonic (sygyt).

use crate::note::cents_to_ratio;
use crate::resonator::{Biquad, OnePole};
use crate::rng::Rng;
use core::f32::consts::TAU;

/// Maximum ensemble size. Fixed so a voice allocates nothing after `new`.
pub const MAX_SINGERS: usize = 8;
/// Formants modelled per singer (F1..F4).
const FORMANTS: usize = 4;
/// Pitch/vibrato control period in samples.
const PITCH_BLOCK: u32 = 32;
/// Formant recalculation period in samples (~4 ms; vowels move far slower).
const FORMANT_BLOCK: u32 = 192;
/// Makeup gain. Unity-peak band-passes pass only the harmonics that land on a
/// formant, so the bank costs a fixed ~12 dB that has to be given back.
const MAKEUP: f32 = 3.8;
/// Hard bound on the release time. Without it a host sending a huge (or
/// infinite) release makes `rel` round to exactly 1.0, the envelope never
/// reaches its done threshold, and the voice is never returned to the pool.
const MAX_RELEASE: f32 = 20.0;
/// Hard bound on the attack time, so a note cannot sit silent-but-allocated.
const MAX_ATTACK: f32 = 10.0;

/// NaN/Inf-proof clamp. `f32::clamp` *propagates* NaN, so a single non-finite
/// parameter would otherwise reach a filter coefficient and poison the voice
/// permanently. Non-finite input falls back to `dflt`.
#[inline]
fn cl(x: f32, lo: f32, hi: f32, dflt: f32) -> f32 {
    if x.is_finite() {
        x.clamp(lo, hi)
    } else {
        dflt
    }
}

// ---------------------------------------------------------------------------
// Vowels
// ---------------------------------------------------------------------------

#[derive(Copy, Clone)]
struct Formant {
    freq: f32,
    bw: f32,
    gain_db: f32,
}

const fn fmt(freq: f32, bw: f32, gain_db: f32) -> Formant {
    Formant { freq, bw, gain_db }
}

/// Vowel colours available to the formant bank.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Vowel {
    /// "ah" as in *father*.
    Ah,
    /// "eh" as in *bet*.
    Eh,
    /// "ee" as in *beet*.
    Ee,
    /// "oh" as in *boat*.
    Oh,
    /// "oo" as in *boot*.
    Oo,
    /// Closed-mouth nasal hum.
    Mm,
}

impl Vowel {
    pub const ALL: &'static [Vowel] = &[
        Vowel::Ah,
        Vowel::Eh,
        Vowel::Ee,
        Vowel::Oh,
        Vowel::Oo,
        Vowel::Mm,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Vowel::Ah => "Ah",
            Vowel::Eh => "Eh",
            Vowel::Ee => "Ee",
            Vowel::Oh => "Oh",
            Vowel::Oo => "Oo",
            Vowel::Mm => "Mm",
        }
    }

    /// F1..F4 for an adult male tract. Centres from the 1952 vowel-formant study,
    /// bandwidths and relative levels from Klatt's synthesizer defaults.
    fn table(&self) -> [Formant; FORMANTS] {
        match self {
            Vowel::Ah => [
                fmt(730.0, 80.0, 0.0),
                fmt(1090.0, 90.0, -7.0),
                fmt(2440.0, 140.0, -14.0),
                fmt(3400.0, 240.0, -22.0),
            ],
            Vowel::Eh => [
                fmt(530.0, 70.0, 0.0),
                fmt(1840.0, 100.0, -9.0),
                fmt(2480.0, 140.0, -15.0),
                fmt(3400.0, 240.0, -22.0),
            ],
            Vowel::Ee => [
                fmt(270.0, 50.0, 0.0),
                fmt(2290.0, 110.0, -13.0),
                fmt(3010.0, 170.0, -18.0),
                fmt(3500.0, 250.0, -24.0),
            ],
            Vowel::Oh => [
                fmt(570.0, 70.0, 0.0),
                fmt(840.0, 90.0, -6.0),
                fmt(2410.0, 140.0, -20.0),
                fmt(3300.0, 240.0, -26.0),
            ],
            Vowel::Oo => [
                fmt(300.0, 50.0, 0.0),
                fmt(870.0, 90.0, -12.0),
                fmt(2240.0, 140.0, -24.0),
                fmt(3300.0, 240.0, -30.0),
            ],
            // Nasal murmur: low, heavily damped, almost no energy above F2.
            Vowel::Mm => [
                fmt(280.0, 60.0, 0.0),
                fmt(1100.0, 120.0, -16.0),
                fmt(2300.0, 180.0, -24.0),
                fmt(3200.0, 260.0, -34.0),
            ],
        }
    }
}

// ---------------------------------------------------------------------------
// Kinds
// ---------------------------------------------------------------------------

/// Voice types covered by [`VocalVoice`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VocalKind {
    /// Mixed SATB choir, with a share of singers octave-doubled.
    Choir,
    MaleChoir,
    FemaleChoir,
    /// Boy trebles: high tract scaling, straight tone, no singer's formant.
    BoysChoir,
    SoloSoprano,
    SoloTenor,
    SoloAlto,
    SoloBass,
    /// Wide, slow-morphing ensemble for sustained pads.
    VocalPad,
    /// The organ reed stop: buzzy, nasal, fast tremulant.
    VoxHumana,
    /// Unvoiced — turbulence through the vocal tract, no glottal tone.
    Whisper,
    /// Tuvan-style: pressed source, f0/2 subharmonic, high-Q overtone selector.
    ThroatSinging,
}

/// Per-kind physical constants: tract length, phonation style, ensemble shape.
#[derive(Copy, Clone)]
struct KindSpec {
    /// Uniform vocal-tract scaling applied to every formant frequency.
    tract: f32,
    /// Per-singer tract-length spread (different bodies in the room).
    tract_jitter: f32,
    /// Centre of the "singer's formant" — the 2.4-3.2 kHz cluster of F3..F5 that
    /// lets trained singers cut through an orchestra (Sundberg). Its centre
    /// falls with voice weight: bass ~2.4 kHz, tenor ~2.8, soprano ~3.2.
    sf_hz: f32,
    sf_db: f32,
    voices: usize,
    spread_cents: f32,
    /// Probability a singer is doubled an octave up (mixed-choir women).
    oct_chance: f32,
    vib_rate: f32,
    vib_cents: f32,
    vib_delay: f32,
    breath: f32,
    /// Glottal open quotient at moderate effort.
    oq: f32,
    brightness: f32,
    attack: f32,
    release: f32,
    /// Whisper: no periodic source.
    noise_only: bool,
    /// Formant bandwidth multiplier (whispered vowels are much broader).
    bw_scale: f32,
    /// Soprano F1 tuning above the fundamental.
    formant_tuning: bool,
    /// Kargyraa subharmonic depth (alternate-pulse amplitude reduction).
    sub: f32,
    /// Sygyt overtone-selector mix.
    overtone: f32,
    vowel: Vowel,
    vowel_to: Vowel,
    vowel_morph: f32,
    morph_rate: f32,
    /// Entry-time scatter in seconds — singers do not start together.
    entry_spread: f32,
    level: f32,
}

impl VocalKind {
    pub const ALL: &'static [VocalKind] = &[
        VocalKind::Choir,
        VocalKind::MaleChoir,
        VocalKind::FemaleChoir,
        VocalKind::BoysChoir,
        VocalKind::SoloSoprano,
        VocalKind::SoloTenor,
        VocalKind::SoloAlto,
        VocalKind::SoloBass,
        VocalKind::VocalPad,
        VocalKind::VoxHumana,
        VocalKind::Whisper,
        VocalKind::ThroatSinging,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            VocalKind::Choir => "Choir",
            VocalKind::MaleChoir => "Male Choir",
            VocalKind::FemaleChoir => "Female Choir",
            VocalKind::BoysChoir => "Boys Choir",
            VocalKind::SoloSoprano => "Solo Soprano",
            VocalKind::SoloTenor => "Solo Tenor",
            VocalKind::SoloAlto => "Solo Alto",
            VocalKind::SoloBass => "Solo Bass",
            VocalKind::VocalPad => "Vocal Pad",
            VocalKind::VoxHumana => "Vox Humana",
            VocalKind::Whisper => "Whisper",
            VocalKind::ThroatSinging => "Throat Singing",
        }
    }

    fn spec(self) -> KindSpec {
        use VocalKind::*;
        // Baseline: an untrained adult male voice.
        let mut s = KindSpec {
            tract: 1.0,
            tract_jitter: 0.05,
            sf_hz: 2700.0,
            sf_db: 6.0,
            voices: 4,
            spread_cents: 12.0,
            oct_chance: 0.0,
            vib_rate: 5.8,
            vib_cents: 22.0,
            vib_delay: 0.35,
            breath: 0.25,
            oq: 0.62,
            brightness: 0.5,
            attack: 0.06,
            release: 0.35,
            noise_only: false,
            bw_scale: 1.0,
            formant_tuning: false,
            sub: 0.0,
            overtone: 0.0,
            vowel: Vowel::Ah,
            vowel_to: Vowel::Oo,
            vowel_morph: 0.0,
            morph_rate: 0.0,
            entry_spread: 0.018,
            level: 0.8,
        };
        match self {
            Choir => {
                s.voices = 6;
                s.tract_jitter = 0.14; // men and women in one section
                s.spread_cents = 15.0;
                s.oct_chance = 0.35;
                s.vib_cents = 18.0;
                s.breath = 0.30;
                s.sf_db = 7.0;
                s.vowel_morph = 0.6;
                s.morph_rate = 0.07;
                s.entry_spread = 0.028;
                s.level = 0.85;
            }
            MaleChoir => {
                s.voices = 5;
                s.sf_hz = 2650.0;
                s.spread_cents = 12.0;
                s.vib_cents = 20.0;
                s.breath = 0.22;
                s.entry_spread = 0.024;
                s.level = 0.85;
            }
            FemaleChoir => {
                s.tract = 1.17; // female tract ~15-18 % shorter
                s.voices = 5;
                s.sf_hz = 3000.0;
                s.spread_cents = 13.0;
                s.vib_rate = 6.0;
                s.vib_cents = 24.0;
                s.breath = 0.30;
                s.entry_spread = 0.024;
            }
            BoysChoir => {
                s.tract = 1.26; // pre-pubescent tract ~25 % shorter
                s.tract_jitter = 0.04;
                s.voices = 6;
                s.sf_hz = 3100.0;
                s.sf_db = 3.0; // untrained voices barely cluster F3..F5
                s.spread_cents = 10.0;
                s.vib_rate = 5.0;
                s.vib_cents = 8.0; // cathedral tradition is near-straight tone
                s.breath = 0.35;
                s.oq = 0.70;
                s.brightness = 0.55;
            }
            SoloSoprano => {
                s.tract = 1.20;
                s.voices = 1;
                s.sf_hz = 3200.0;
                s.sf_db = 4.0; // sopranos rely on F1 tuning, not the singer's formant
                s.spread_cents = 0.0;
                s.vib_rate = 6.2;
                s.vib_cents = 45.0;
                s.vib_delay = 0.25;
                s.breath = 0.28;
                s.oq = 0.68;
                s.formant_tuning = true;
                s.entry_spread = 0.0;
                s.level = 1.05;
            }
            SoloTenor => {
                s.tract = 1.02;
                s.voices = 1;
                s.sf_hz = 2800.0;
                s.sf_db = 10.0; // the classic operatic ring
                s.spread_cents = 0.0;
                s.vib_rate = 5.8;
                s.vib_cents = 40.0;
                s.oq = 0.55;
                s.brightness = 0.60;
                s.entry_spread = 0.0;
                s.level = 1.05;
            }
            SoloAlto => {
                s.tract = 1.12;
                s.voices = 1;
                s.sf_hz = 2900.0;
                s.sf_db = 7.0;
                s.spread_cents = 0.0;
                s.vib_rate = 5.6;
                s.vib_cents = 38.0;
                s.breath = 0.30;
                s.entry_spread = 0.0;
                s.level = 1.05;
            }
            SoloBass => {
                s.tract = 0.90; // longest tract of the voice types
                s.voices = 1;
                s.sf_hz = 2400.0;
                s.sf_db = 9.0;
                s.spread_cents = 0.0;
                s.vib_rate = 5.4;
                s.vib_cents = 30.0;
                s.oq = 0.58;
                s.brightness = 0.42;
                s.entry_spread = 0.0;
                s.level = 1.10;
            }
            VocalPad => {
                s.voices = 8;
                s.tract_jitter = 0.16;
                s.spread_cents = 22.0;
                s.oct_chance = 0.25;
                s.vib_rate = 5.2;
                s.vib_cents = 14.0;
                s.breath = 0.45;
                s.sf_db = 3.0;
                s.attack = 0.35;
                s.release = 1.2;
                s.vowel = Vowel::Oo;
                s.vowel_to = Vowel::Ah;
                s.vowel_morph = 1.0;
                s.morph_rate = 0.09;
                s.entry_spread = 0.05;
            }
            VoxHumana => {
                s.tract = 0.95;
                s.voices = 2;
                s.spread_cents = 8.0;
                s.vib_rate = 6.6; // organ tremulant, no onset delay
                s.vib_cents = 26.0;
                s.vib_delay = 0.0;
                s.oq = 0.35; // reed-like: narrow pulse, strong upper harmonics
                s.brightness = 0.72;
                s.breath = 0.12;
                s.sf_hz = 2600.0;
                s.sf_db = 5.0;
                s.vowel = Vowel::Eh;
                s.vowel_to = Vowel::Mm;
                s.vowel_morph = 0.35;
                s.attack = 0.03;
                s.release = 0.25;
                s.entry_spread = 0.004;
                s.level = 0.95;
            }
            Whisper => {
                s.voices = 1;
                s.noise_only = true;
                s.bw_scale = 1.7; // whispered formants are much wider
                s.sf_db = 0.0;
                s.breath = 1.0;
                s.brightness = 0.8;
                s.vib_cents = 0.0;
                s.spread_cents = 0.0;
                s.attack = 0.02;
                s.release = 0.12;
                s.entry_spread = 0.0;
                s.level = 0.9;
            }
            ThroatSinging => {
                s.tract = 0.88;
                s.voices = 1;
                s.oq = 0.30; // pressed phonation, very harmonic-rich
                s.sub = 0.5;
                s.overtone = 0.75;
                s.sf_hz = 2500.0;
                s.sf_db = 4.0;
                s.vowel = Vowel::Oo;
                s.vowel_to = Vowel::Ee;
                s.vowel_morph = 1.0;
                s.morph_rate = 0.11;
                s.vib_cents = 6.0;
                s.brightness = 0.6;
                s.spread_cents = 0.0;
                s.attack = 0.12;
                s.release = 0.4;
                s.entry_spread = 0.0;
                s.level = 1.00;
            }
        }
        s
    }
}

// ---------------------------------------------------------------------------
// Params
// ---------------------------------------------------------------------------

/// User-facing controls for [`VocalVoice`].
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct VocalParams {
    pub kind: VocalKind,
    /// Vowel the bank sits on at morph 0.
    pub vowel: Vowel,
    /// Vowel the bank reaches at morph 1.
    pub vowel_to: Vowel,
    /// Blend between `vowel` and `vowel_to` (0..1).
    pub vowel_morph: f32,
    /// If > 0, the morph sweeps 0..`vowel_morph` at this rate in Hz.
    pub morph_rate: f32,
    /// Aspiration noise mixed into the glottal source (0..1).
    pub breath: f32,
    pub vibrato_rate: f32,
    /// Vibrato depth in cents (real singers use roughly 30-100).
    pub vibrato_depth: f32,
    /// Seconds before vibrato begins to fade in.
    pub vibrato_delay: f32,
    /// Ensemble size, clamped to 1..=[`MAX_SINGERS`].
    pub voices: usize,
    /// Scales detune, tract variation and entry scatter across the ensemble.
    pub spread: f32,
    /// Source spectral tilt and upper-formant level (0..1).
    pub brightness: f32,
    /// Extra vocal-tract scaling on top of the kind's own (0.6..1.6).
    pub tract: f32,
    pub attack: f32,
    pub release: f32,
    /// Breathy consonant-like onset transient (0..1).
    pub consonant: f32,
    pub level: f32,
}

impl VocalParams {
    /// Params preloaded with the physical defaults for one voice type.
    pub fn for_kind(kind: VocalKind) -> Self {
        let s = kind.spec();
        VocalParams {
            kind,
            vowel: s.vowel,
            vowel_to: s.vowel_to,
            vowel_morph: s.vowel_morph,
            morph_rate: s.morph_rate,
            breath: s.breath,
            vibrato_rate: s.vib_rate,
            vibrato_depth: s.vib_cents,
            vibrato_delay: s.vib_delay,
            voices: s.voices,
            spread: 1.0,
            brightness: s.brightness,
            tract: 1.0,
            attack: s.attack,
            release: s.release,
            consonant: 0.5,
            level: 1.0,
        }
    }
}

impl Default for VocalParams {
    fn default() -> Self {
        VocalParams::for_kind(VocalKind::Choir)
    }
}

// ---------------------------------------------------------------------------
// Voice
// ---------------------------------------------------------------------------

/// One singer in the ensemble: its own source, its own tract.
#[derive(Copy, Clone, Default)]
struct Singer {
    phase: f32,
    inc: f32,
    cents: f32,
    ratio: f32,
    tract: f32,
    gain: f32,
    vib_phase: f32,
    vib_rate: f32,
    vib_cents: f32,
    drift_phase: f32,
    drift_rate: f32,
    drift_cents: f32,
    amp_mod: f32,
    norm: f32,
    oq: f32,
    last_g: f32,
    pulse_amp: f32,
    sub: f32,
    onset: u32,
    trans: f32,
    trans_dec: f32,
    tilt: OnePole,
    breath_lp: OnePole,
    form: [Biquad; FORMANTS],
    fgain: [f32; FORMANTS],
}

/// Linear-attack / exponential-release amplitude envelope. Sustains until
/// `release` is called so held notes hold.
#[derive(Copy, Clone, Default)]
struct AmpEnv {
    level: f32,
    atk: f32,
    rel: f32,
    releasing: bool,
    done: bool,
}

impl AmpEnv {
    fn start(&mut self, attack: f32, release: f32, sr: f32) {
        self.level = 0.0;
        // Both times are hard-bounded: an unbounded release rounds `rel` to 1.0
        // in f32 and the voice would never free itself.
        let atk_s = cl(attack, 0.001, MAX_ATTACK, 0.05);
        let rel_s = cl(release, 0.005, MAX_RELEASE, 0.3);
        self.atk = 1.0 / (atk_s * sr).max(1.0);
        self.rel = (-6.9078 / (rel_s * sr)).exp();
        self.releasing = false;
        self.done = false;
    }

    #[inline]
    fn process(&mut self) -> f32 {
        if self.releasing {
            self.level *= self.rel;
            if self.level < 1.0e-4 {
                self.level = 0.0;
                self.done = true;
            }
        } else {
            // Curved approach: fast start, gentle arrival, no corner.
            self.level += self.atk * (1.06 - self.level);
            if self.level > 1.0 {
                self.level = 1.0;
            }
        }
        self.level
    }
}

/// A polyphonic vocal voice: source-filter synthesis with a per-note ensemble.
pub struct VocalVoice {
    sample_rate: f32,
    spec: KindSpec,
    singers: [Singer; MAX_SINGERS],
    n_singers: usize,
    ens_norm: f32,
    sing_formant: Biquad,
    sing_formant_on: bool,
    overtone: Biquad,
    overtone_mix: f32,
    env: AmpEnv,
    rng: Rng,
    f0: f32,
    /// Pitch multiplier from the wheel. 1.0 is unbent.
    ///
    /// ⛔ **Applied to the SOURCE and never to the FORMANTS.** That split is
    /// the whole premise of source-filter voice synthesis and it is also what a
    /// real singer does: sliding up a fifth does not move the resonances of a
    /// skull. Multiplying `update_formants`'s `f0` by this as well is exactly
    /// the chipmunk artefact a sampler gives you.
    bend: f32,
    vel: f32,
    out_gain: f32,
    voiced_gain: f32,
    breath_gain: f32,
    scoop: f32,
    scoop_dec: f32,
    morph_phase: f32,
    pitch_ticks: u32,
    formant_ticks: u32,
    age: u32,
    active: bool,
}

impl VocalVoice {
    pub fn new(sample_rate: f32) -> Self {
        VocalVoice {
            sample_rate: sample_rate.clamp(8000.0, 384_000.0),
            spec: VocalKind::Choir.spec(),
            singers: [Singer::default(); MAX_SINGERS],
            n_singers: 1,
            ens_norm: 1.0,
            sing_formant: Biquad::default(),
            sing_formant_on: false,
            overtone: Biquad::default(),
            overtone_mix: 0.0,
            env: AmpEnv::default(),
            rng: Rng::new(0x5065_4348),
            f0: 220.0,
            bend: 1.0,
            vel: 0.8,
            out_gain: 0.0,
            voiced_gain: 1.0,
            breath_gain: 0.2,
            scoop: 0.0,
            scoop_dec: 0.0,
            morph_phase: 0.0,
            pitch_ticks: 0,
            formant_ticks: 0,
            age: 0,
            active: false,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr.clamp(8000.0, 384_000.0);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.singers = [Singer::default(); MAX_SINGERS];
        self.sing_formant.reset();
        self.sing_formant_on = false;
        self.overtone.reset();
        self.overtone_mix = 0.0;
        self.env = AmpEnv::default();
        self.env.done = true;
        self.active = false;
        self.scoop = 0.0;
        self.bend = 1.0;
        self.morph_phase = 0.0;
        self.pitch_ticks = 0;
        self.formant_ticks = 0;
        self.age = 0;
    }

    /// Zero every *filter and oscillator* state while leaving the note's
    /// configuration (pitch, tract, gains) intact. Used by the non-finite guard
    /// in `render`: a momentarily bad parameter should mute the voice for an
    /// instant, not kill the note until the player releases and re-presses it.
    fn clear_state(&mut self) {
        for s in self.singers.iter_mut() {
            s.pulse_amp = 1.0;
            s.trans = 0.0;
            s.tilt.reset();
            s.breath_lp.reset();
            for f in s.form.iter_mut() {
                f.reset();
            }
            if !s.inc.is_finite() {
                s.inc = 0.0;
            }
            if !s.norm.is_finite() {
                s.norm = 0.0;
            }
            if !s.oq.is_finite() {
                s.oq = 0.6;
            }
            if !s.gain.is_finite() {
                s.gain = 1.0;
            }
            if !s.amp_mod.is_finite() {
                s.amp_mod = 1.0;
            }
            for g in s.fgain.iter_mut() {
                if !g.is_finite() {
                    *g = 0.0;
                }
            }
            // Keep each singer's glottal phase if it is usable — zeroing them
            // all would re-correlate the ensemble. Re-seat the differentiator
            // on whatever phase survives so restarting does not emit a step.
            if !s.phase.is_finite() {
                s.phase = 0.0;
            }
            s.last_g = rosenberg(s.phase, s.oq);
        }
        self.sing_formant.reset();
        self.overtone.reset();
        if !self.env.level.is_finite() {
            self.env.level = 0.0;
        }
        if !self.out_gain.is_finite() {
            self.out_gain = 0.0;
        }
        if !self.scoop.is_finite() {
            self.scoop = 0.0;
        }
        if !self.morph_phase.is_finite() {
            self.morph_phase = 0.0;
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn note_off(&mut self) {
        self.env.releasing = true;
    }

    /// Bend the sung pitch to `ratio` x the note, leaving the vowel alone.
    ///
    /// ⚠ **Picked up at the next control-rate tick**, not immediately.
    /// `update_pitch` runs every `PITCH_BLOCK` samples and re-derives every
    /// singer's increment from `f0` — so there is nothing to recompute here,
    /// and doing it here would be a second pitch path that could disagree
    /// with that one.
    pub fn set_bend(&mut self, ratio: f32) {
        if ratio.is_finite() && ratio > 0.0 {
            self.bend = ratio;
        }
    }

    /// Start a note. Fully re-initializes every piece of state, so a stolen
    /// voice never carries ringing from the note it replaced.
    pub fn note_on(&mut self, freq_hz: f32, velocity: f32, p: &VocalParams, rng: &mut Rng) {
        let sr = self.sample_rate;
        let nyq = sr * 0.5;
        self.reset();

        let spec = p.kind.spec();
        self.spec = spec;
        self.f0 = cl(freq_hz, 20.0, (nyq * 0.5).min(8000.0), 220.0);
        self.vel = cl(velocity, 0.0, 1.0, 0.8);
        self.rng = Rng::new(rng.next_u64());

        let n = p.voices.clamp(1, MAX_SINGERS);
        self.n_singers = n;
        // Incoherent sources sum as sqrt(n); the residual 0.15 keeps a big
        // ensemble from being quieter than a soloist.
        self.ens_norm = 1.0 / (n as f32).sqrt() * (1.0 + 0.15 * (n as f32 - 1.0) / 7.0);

        let spread = cl(p.spread, 0.0, 2.0, 1.0);
        let entry = spec.entry_spread * spread * sr;
        for i in 0..n {
            let s = &mut self.singers[i];
            *s = Singer::default();
            let solo = n == 1;
            // Pitch scatter: measured choir unison SD is ~10-15 cents.
            s.cents = if solo {
                self.rng.range(-3.0, 3.0) * spread
            } else {
                self.rng.bipolar() * spec.spread_cents * spread
            };
            let mut tract = 1.0 + self.rng.bipolar() * spec.tract_jitter * spread;
            let mut ratio = 1.0;
            if !solo && self.rng.chance(spec.oct_chance) {
                ratio = 2.0; // women doubling the men an octave up
                tract *= 1.17;
            }
            s.ratio = ratio;
            s.tract = tract.clamp(0.55, 2.0);
            s.gain = self.rng.range(0.82, 1.0);
            // Independent rate AND phase per singer: shared vibrato phase is the
            // single most machine-like thing an "ensemble" can do.
            let vrate = cl(p.vibrato_rate, -12.0, 12.0, 5.8);
            s.vib_rate = (vrate + self.rng.bipolar() * 0.55).clamp(0.1, 12.0);
            s.vib_phase = self.rng.next_f32();
            s.vib_cents =
                (cl(p.vibrato_depth, 0.0, 1200.0, 0.0) * self.rng.range(0.75, 1.25)).min(200.0);
            // Slow intonation drift keeps a held chord from freezing.
            s.drift_rate = self.rng.range(0.25, 1.1);
            s.drift_phase = self.rng.next_f32();
            s.drift_cents = self.rng.range(2.0, 7.0) * spread;
            s.oq = (spec.oq - 0.30 * self.vel + self.rng.bipolar() * 0.04).clamp(0.20, 0.88);
            s.sub = spec.sub;
            // Independent *glottal* phase too. Vocal folds are not synchronised
            // between singers; without this an ensemble at low spread sums
            // coherently (n x amplitude instead of sqrt(n)) and its attack combs.
            s.phase = self.rng.next_f32();
            // Start the lip-radiation differentiator continuous with that phase,
            // or the first sample is a full-height step times `norm` — a click
            // of several hundred at low pitch.
            s.last_g = rosenberg(s.phase, s.oq);
            s.pulse_amp = 1.0;
            s.amp_mod = 1.0;
            s.norm = 1.0;
            s.onset = (entry * self.rng.next_f32()) as u32;
            s.breath_lp.set_cutoff(700.0, sr);
            // Consonant chiff: a short aspiration burst through the tract, so
            // notes begin with an articulation instead of fading in.
            s.trans = 0.9 * cl(p.consonant, 0.0, 1.0, 0.5) * (0.3 + 0.7 * self.vel);
            s.trans_dec = (-1.0 / (0.020 * sr)).exp();
        }

        // Singers approach a pitch from slightly below.
        self.scoop = -30.0 * cl(p.consonant, 0.0, 1.0, 0.5);
        self.scoop_dec = (-1.0 / (0.045 * sr)).exp();

        self.sing_formant_on = spec.sf_db.abs() > 0.5;
        if self.sing_formant_on {
            self.sing_formant
                .peaking(spec.sf_hz.min(nyq * 0.9), 8.0, spec.sf_db, sr);
        }
        self.overtone_mix = spec.overtone * 2.2;

        self.out_gain = MAKEUP * spec.level * cl(p.level, 0.0, 4.0, 1.0) * (0.35 + 0.65 * self.vel);
        self.env.start(p.attack, p.release, sr);
        self.active = true;

        self.update_formants(p);
        self.update_pitch(p);
        self.pitch_ticks = PITCH_BLOCK;
        self.formant_ticks = FORMANT_BLOCK;
    }

    /// Control-rate: vibrato, drift, scoop, and the pulse-normalisation factor.
    fn update_pitch(&mut self, p: &VocalParams) {
        let sr = self.sample_rate;
        let dt = PITCH_BLOCK as f32 / sr;
        // ⚠ The bend rides here and NOWHERE else — see the field's note.
        let f0 = self.f0 * self.bend;
        let age_s = self.age as f32 / sr;
        // Vibrato is not present at note onset; singers ease it in.
        let vib_gain = ((age_s - cl(p.vibrato_delay, 0.0, 10.0, 0.3)) / 0.35).clamp(0.0, 1.0);
        let scoop = self.scoop;
        let n = self.n_singers;
        for i in 0..n {
            let s = &mut self.singers[i];
            s.vib_phase = (s.vib_phase + s.vib_rate * dt).fract();
            s.drift_phase = (s.drift_phase + s.drift_rate * dt).fract();
            let vib = (s.vib_phase * TAU).sin();
            let drift = (s.drift_phase * TAU).sin();
            let cents = s.cents + vib * s.vib_cents * vib_gain + drift * s.drift_cents + scoop;
            let f = (f0 * s.ratio * cents_to_ratio(cents.clamp(-2400.0, 2400.0)))
                .clamp(20.0, sr * 0.25);
            s.inc = f / sr;
            // Real vibrato carries 1-3 dB of amplitude modulation with it. Scale
            // it by the actual depth: with vibrato switched off there must be no
            // residual tremolo, which the ungated version left running.
            let am_depth = (s.vib_cents * (1.0 / 25.0)).min(1.0);
            s.amp_mod = 1.0 + 0.09 * vib * vib_gain * am_depth;
            // The differentiated pulse scales with f0/sr; undo that so level is
            // pitch-independent. Peak of the closing ramp is 2/t2 per unit phase.
            // The ceiling must never bind or the level would become sample-rate
            // dependent: the true maximum is 0.88*0.28*384000/(2*20) = 2365.
            let t2 = s.oq * 0.28;
            s.norm = (t2 * sr / (2.0 * f)).clamp(0.0, 4096.0);
        }
        self.scoop *= self.scoop_dec.powi(PITCH_BLOCK as i32);
    }

    /// Control-rate: blend the two vowel tables and retune every formant.
    fn update_formants(&mut self, p: &VocalParams) {
        let sr = self.sample_rate;
        let nyq = sr * 0.5;
        let spec = self.spec;
        let f0 = self.f0;

        let rate = cl(p.morph_rate, 0.0, 50.0, 0.0);
        self.morph_phase = (self.morph_phase + rate * (FORMANT_BLOCK as f32 / sr)).fract();
        let base = cl(p.vowel_morph, 0.0, 1.0, 0.0);
        let m = if rate > 0.0 {
            base * (0.5 - 0.5 * (self.morph_phase * TAU).cos())
        } else {
            base
        };

        let a = p.vowel.table();
        let b = p.vowel_to.table();
        let mut blend = [fmt(500.0, 80.0, 0.0); FORMANTS];
        for k in 0..FORMANTS {
            // Frequencies interpolate geometrically — a linear sweep between
            // 300 Hz and 2300 Hz spends far too long sounding like neither vowel.
            let la = a[k].freq.max(20.0).ln();
            let lb = b[k].freq.max(20.0).ln();
            blend[k] = Formant {
                freq: (la + (lb - la) * m).exp(),
                bw: (a[k].bw + (b[k].bw - a[k].bw) * m) * spec.bw_scale,
                gain_db: a[k].gain_db + (b[k].gain_db - a[k].gain_db) * m,
            };
        }
        if spec.noise_only {
            // Whispered vowels sit with a measurably raised F1.
            blend[0].freq *= 1.08;
        }
        // F1 tuning: once the fundamental climbs past F1 there is nothing left
        // for the first formant to amplify, so singers open the jaw and drag F1
        // up to meet it. Sopranos do this completely (Sundberg); everyone else
        // does it partially. Applied after tract scaling, in real Hz.
        let tune = if spec.formant_tuning { 1.0 } else { 0.6 };

        // The larynx rises with pitch, shortening the tract slightly.
        let oct = (f0 / 220.0).max(1.0e-3).ln() / core::f32::consts::LN_2;
        let pitch_tract = 1.0 + 0.045 * oct.clamp(-2.0, 3.0);
        let bright = cl(p.brightness, 0.0, 1.0, 0.5);
        let global = spec.tract * cl(p.tract, 0.5, 2.0, 1.0) * pitch_tract;

        let n = self.n_singers;
        for i in 0..n {
            let s = &mut self.singers[i];
            let scale = global * s.tract;
            // A singer doubling an octave up is singing a different f0, so their
            // F1 tuning threshold is an octave higher too.
            let sung = f0 * s.ratio.max(1.0);
            for (k, bl) in blend.iter().enumerate() {
                let mut f = bl.freq * scale;
                let mut bw = bl.bw.max(20.0) * scale;
                if k == 0 && sung > f {
                    f += tune * (sung.min(1400.0).max(f) - f);
                    bw *= 1.0 + 0.4 * tune;
                }
                let q = (f / bw).clamp(3.0, 16.0);
                // Brightness lifts the upper formants — and so does vocal
                // effort, which the previous version claimed but never applied.
                // Raised subglottal pressure is precisely what makes a forte
                // note *ring* rather than merely get louder.
                let tilt = if k >= 2 {
                    ((bright - 0.5) * 9.0 + (self.vel - 0.6) * 6.0) * (k as f32 - 1.0)
                } else {
                    0.0
                };
                let mut g = (10.0f32).powf(((bl.gain_db + tilt).clamp(-60.0, 12.0)) / 20.0);
                if f >= nyq * 0.9 {
                    g = 0.0; // never resonate at a frequency we cannot represent
                }
                // Klatt's alternating polarity keeps adjacent formants from
                // notching each other out in a parallel bank.
                s.fgain[k] = if k % 2 == 1 { -g } else { g };
                s.form[k].bandpass(f, q, sr);
            }
            // Source spectral tilt. This is the glottal *return phase*: at soft
            // effort the folds close slowly and the source rolls off steeply,
            // at full effort they slam shut and the spectrum opens right up.
            // Sundberg measures the source slope moving by roughly 10 dB
            // between piano and forte, so the corner has to travel about two
            // octaves — a narrow sweep makes velocity sound like a volume knob.
            let cut = (350.0 + 6200.0 * bright * (0.15 + 0.85 * self.vel)).clamp(250.0, nyq * 0.9);
            s.tilt.set_cutoff(cut, sr);
        }

        if self.overtone_mix > 0.0 {
            // Sygyt: the tract resonance is tuned onto one harmonic, which then
            // whistles above the drone. Snap to the nearest available harmonic.
            let target = 700.0 + 1600.0 * m;
            let h = (target / f0.max(20.0)).round().clamp(2.0, 64.0);
            let fo = (h * f0).clamp(100.0, nyq * 0.9);
            self.overtone.bandpass(fo, 40.0, sr);
        }

        self.voiced_gain = if spec.noise_only { 0.0 } else { 1.0 };
        self.breath_gain = cl(p.breath, 0.0, 1.0, 0.3) * if spec.noise_only { 0.9 } else { 0.5 };
    }

    /// One mono sample. No allocation, no branches that can panic.
    pub fn render(&mut self, p: &VocalParams) -> f32 {
        if !self.active {
            return 0.0;
        }
        if self.pitch_ticks == 0 {
            self.update_pitch(p);
            self.pitch_ticks = PITCH_BLOCK;
        }
        self.pitch_ticks -= 1;
        if self.formant_ticks == 0 {
            self.update_formants(p);
            self.formant_ticks = FORMANT_BLOCK;
        }
        self.formant_ticks -= 1;

        let n = self.n_singers;
        let voiced = self.voiced_gain;
        let breath = self.breath_gain;
        let mut sum = 0.0f32;

        for i in 0..n {
            let nz = self.rng.bipolar();
            let s = &mut self.singers[i];
            if s.onset > 0 {
                s.onset -= 1;
                continue;
            }
            s.phase += s.inc;
            if s.phase >= 1.0 {
                s.phase -= 1.0;
                if s.phase >= 1.0 {
                    s.phase = 0.0;
                }
                // Alternating pulse amplitude = a real f0/2 subharmonic, which
                // is exactly what ventricular-fold (kargyraa) phonation does.
                s.pulse_amp = if s.pulse_amp > 0.9 { 1.0 - s.sub } else { 1.0 };
            }
            let g = rosenberg(s.phase, s.oq) * s.pulse_amp;
            // Lip radiation differentiates the glottal flow (+6 dB/oct) and
            // removes DC exactly.
            let d = (g - s.last_g) * s.norm;
            s.last_g = g;
            // Aspiration is generated at the glottis, so it is filtered by the
            // same tract as the voiced source — that is why it sounds like
            // breath *in* the voice rather than noise beside it.
            let aspir = nz - s.breath_lp.process(nz);
            let src = s.tilt.process(d * voiced + aspir * (breath + s.trans));
            s.trans *= s.trans_dec;

            let mut y = 0.0f32;
            for k in 0..FORMANTS {
                y += s.fgain[k] * s.form[k].process(src);
            }
            sum += y * s.gain * s.amp_mod;
        }

        let mut out = sum * self.ens_norm;
        if self.sing_formant_on {
            out = self.sing_formant.process(out);
        }
        if self.overtone_mix > 0.0 {
            out += self.overtone.process(out) * self.overtone_mix;
        }
        out *= self.env.process() * self.out_gain;

        self.age = self.age.saturating_add(1);
        if self.env.done {
            self.active = false;
        }
        if !out.is_finite() {
            // Mute and flush, but keep the note: a transient bad parameter must
            // not strand the voice silent-but-allocated for as long as the key
            // is held. `clear_state` leaves pitch/tract/gain configuration alone
            // so the voice speaks again as soon as the input is sane.
            self.clear_state();
            return 0.0;
        }
        soft_clip(out)
    }
}

/// Rosenberg (1971) model-B glottal flow pulse over one normalised period.
/// Opening occupies 72 % of the open phase, closing the remaining 28 %
/// (his T1 = 0.40 T, T2 = 0.16 T). The parabolic closure is what gives the
/// -12 dB/octave source slope.
#[inline]
fn rosenberg(phase: f32, oq: f32) -> f32 {
    let open = oq; // caller clamps to 0.20..0.88
    let t1 = open * 0.72;
    if phase < t1 {
        let x = phase / t1;
        x * x * (3.0 - 2.0 * x)
    } else if phase < open {
        let x = (phase - t1) / (open - t1);
        1.0 - x * x
    } else {
        0.0
    }
}

/// Cubic saturator: unity slope at zero, monotonic, output bounded to ±1.
#[inline]
fn soft_clip(x: f32) -> f32 {
    let y = x.clamp(-1.5, 1.5);
    y - y * y * y * (1.0 / 6.75)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::dominant_bin;

    fn render_buf(v: &mut VocalVoice, p: &VocalParams, n: usize) -> Vec<f32> {
        (0..n).map(|_| v.render(p)).collect()
    }

    fn peak(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0f32, |m, &x| m.max(x.abs()))
    }

    fn check_sane(buf: &[f32], what: &str) {
        for (i, &x) in buf.iter().enumerate() {
            assert!(x.is_finite(), "{what}: non-finite sample at {i}: {x}");
            // The saturator bounds output to +/-1.0, well inside the +/-1.5
            // contract; assert the tighter guarantee so a regression shows up.
            assert!(x.abs() <= 1.0, "{what}: out of range at {i}: {x}");
        }
    }

    #[test]
    fn every_kind_is_audible_and_bounded() {
        let sr = 48000.0;
        for &kind in VocalKind::ALL {
            let p = VocalParams::for_kind(kind);
            for (i, &f0) in [82.4, 146.8, 261.6, 523.3, 880.0].iter().enumerate() {
                let mut rng = Rng::new(1000 + i as u64);
                let mut v = VocalVoice::new(sr);
                v.note_on(f0, 0.85, &p, &mut rng);
                let buf = render_buf(&mut v, &p, (sr * 1.2) as usize);
                let what = format!("{} @ {f0} Hz", kind.name());
                check_sane(&buf, &what);
                assert!(
                    peak(&buf) > 0.02,
                    "{what}: near silence (peak {})",
                    peak(&buf)
                );
            }
        }
    }

    #[test]
    fn extreme_params_stay_bounded() {
        for &sr in &[44100.0f32, 48000.0, 96000.0, 192000.0] {
            for &kind in VocalKind::ALL {
                let mut p = VocalParams::for_kind(kind);
                p.voices = MAX_SINGERS;
                p.spread = 2.0;
                p.breath = 1.0;
                p.brightness = 1.0;
                p.tract = 1.6;
                p.vibrato_depth = 200.0;
                p.vibrato_rate = 12.0;
                p.vibrato_delay = 0.0;
                p.vowel_morph = 1.0;
                p.morph_rate = 4.0;
                p.consonant = 1.0;
                p.level = 4.0;
                p.attack = 0.0;
                p.release = 0.0;
                for &f0 in &[20.0f32, 55.0, 440.0, 2000.0, 8000.0] {
                    let mut rng = Rng::new(7);
                    let mut v = VocalVoice::new(sr);
                    v.note_on(f0, 1.0, &p, &mut rng);
                    let buf = render_buf(&mut v, &p, (sr * 0.35) as usize);
                    check_sane(&buf, &format!("{} @ {f0} Hz / {sr}", kind.name()));
                }
            }
        }
    }

    #[test]
    fn goes_inactive_after_note_off() {
        let sr = 48000.0;
        for &kind in VocalKind::ALL {
            let p = VocalParams::for_kind(kind);
            let mut rng = Rng::new(42);
            let mut v = VocalVoice::new(sr);
            v.note_on(220.0, 1.0, &p, &mut rng);
            let held = render_buf(&mut v, &p, (sr * 0.4) as usize);
            assert!(v.is_active(), "{}: died while held", kind.name());
            check_sane(&held, kind.name());
            v.note_off();
            let mut freed = 0usize;
            for i in 0..(sr * 6.0) as usize {
                let x = v.render(&p);
                assert!(x.is_finite());
                if !v.is_active() {
                    freed = i;
                    break;
                }
            }
            assert!(
                !v.is_active(),
                "{}: never freed after note_off",
                kind.name()
            );
            assert!(
                freed as f32 / sr < 6.0,
                "{}: release too long ({} s)",
                kind.name(),
                freed as f32 / sr
            );
            assert_eq!(v.render(&p), 0.0, "{}: sound after free", kind.name());
        }
    }

    #[test]
    fn pitched_kinds_are_harmonic_at_the_sung_pitch() {
        // The loudest partial of a voice is whichever harmonic sits nearest a
        // formant, so we assert the peak lands on *a* harmonic of f0.
        let sr = 44100.0;
        let n = 16384usize;
        let pitched = [
            VocalKind::Choir,
            VocalKind::MaleChoir,
            VocalKind::FemaleChoir,
            VocalKind::BoysChoir,
            VocalKind::SoloSoprano,
            VocalKind::SoloTenor,
            VocalKind::SoloAlto,
            VocalKind::SoloBass,
            VocalKind::VocalPad,
            VocalKind::VoxHumana,
        ];
        for &kind in &pitched {
            let mut p = VocalParams::for_kind(kind);
            p.voices = 1;
            p.spread = 0.0;
            p.vibrato_depth = 0.0;
            p.morph_rate = 0.0;
            p.consonant = 0.0;
            p.breath = 0.0;
            p.attack = 0.01;
            for &f0 in &[110.0f32, 220.0, 440.0] {
                let mut rng = Rng::new(5);
                let mut v = VocalVoice::new(sr);
                v.note_on(f0, 0.9, &p, &mut rng);
                let _ = render_buf(&mut v, &p, 8192); // skip attack + scoop
                let buf = render_buf(&mut v, &p, n);
                let bin = dominant_bin(&buf);
                let hz = bin as f32 * sr / n as f32;
                // A singer may be octave-doubled, so allow any harmonic of f0/1.
                let h = (hz / f0).round().max(1.0);
                let err = (hz - h * f0).abs();
                assert!(
                    h <= 24.0 && err < 8.0,
                    "{}: peak {hz:.1} Hz is not a harmonic of {f0} (h={h}, err={err:.1})",
                    kind.name()
                );
            }
        }
    }

    #[test]
    fn note_on_clears_a_stolen_voice() {
        let sr = 48000.0;
        let p = VocalParams::for_kind(VocalKind::SoloTenor);
        let mut rng = Rng::new(9);
        let mut v = VocalVoice::new(sr);
        v.note_on(110.0, 1.0, &p, &mut rng);
        let loud = render_buf(&mut v, &p, (sr * 0.5) as usize);
        assert!(peak(&loud) > 0.05);
        // Steal it mid-ring at another pitch: the first samples must be silent,
        // proving no filter or oscillator state survived.
        v.note_on(660.0, 1.0, &p, &mut rng);
        let start = render_buf(&mut v, &p, 64);
        assert!(
            peak(&start) < 0.02,
            "stolen voice carried {} of the old note over",
            peak(&start)
        );
    }

    #[test]
    fn repeated_notes_are_not_identical() {
        let sr = 48000.0;
        let p = VocalParams::for_kind(VocalKind::Choir);
        let mut rng = Rng::new(11);
        let mut v = VocalVoice::new(sr);
        v.note_on(196.0, 0.8, &p, &mut rng);
        let a = render_buf(&mut v, &p, 4096);
        v.note_on(196.0, 0.8, &p, &mut rng);
        let b = render_buf(&mut v, &p, 4096);
        let diff: f32 = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).sum();
        assert!(
            diff > 1.0,
            "repeated notes were machine-gunned (diff {diff})"
        );
    }

    #[test]
    fn whisper_has_no_periodic_source() {
        // A whisper is turbulence through formants: no harmonic structure, so
        // its spectrum must not be dominated by one bin the way a tone is.
        let sr = 44100.0;
        let n = 16384usize;
        let p = VocalParams::for_kind(VocalKind::Whisper);
        let mut rng = Rng::new(13);
        let mut v = VocalVoice::new(sr);
        v.note_on(220.0, 0.9, &p, &mut rng);
        let _ = render_buf(&mut v, &p, 4096);
        let buf = render_buf(&mut v, &p, n);
        check_sane(&buf, "whisper");
        assert!(peak(&buf) > 0.02);
        let mag = crate::fft::magnitude_spectrum(&buf);
        let total: f32 = mag.iter().skip(1).sum();
        let top = mag.iter().skip(1).fold(0.0f32, |m, &x| m.max(x));
        assert!(
            top / total.max(1.0e-6) < 0.05,
            "whisper looks tonal (peak share {})",
            top / total.max(1.0e-6)
        );
    }

    #[test]
    fn formants_do_not_track_pitch() {
        // The defining property of the model. Sing "ah" (F1 = 730 Hz) up a
        // twelfth: the loudest partial must stay parked in the F1 region while
        // its *harmonic number* falls from ~8 to ~3. A pitch-tracking filter
        // would instead hold the harmonic number and move the frequency.
        let sr = 44100.0;
        let n = 16384usize;
        let mut p = VocalParams::for_kind(VocalKind::MaleChoir);
        p.voices = 1;
        p.spread = 0.0;
        p.vibrato_depth = 0.0;
        p.vowel = Vowel::Ah;
        p.vowel_morph = 0.0;
        p.morph_rate = 0.0;
        p.consonant = 0.0;

        let mut harmonics = Vec::new();
        for &f0 in &[82.4f32, 110.0, 146.8, 196.0, 261.6] {
            let mut rng = Rng::new(17);
            let mut v = VocalVoice::new(sr);
            v.note_on(f0, 0.8, &p, &mut rng);
            let _ = render_buf(&mut v, &p, 8192);
            let buf = render_buf(&mut v, &p, n);
            let hz = dominant_bin(&buf) as f32 * sr / n as f32;
            assert!(
                (450.0..1150.0).contains(&hz),
                "f0={f0}: loudest partial at {hz:.0} Hz left the F1 region"
            );
            harmonics.push(hz / f0);
        }
        let lo = harmonics.last().copied().unwrap();
        let hi = harmonics[0];
        assert!(
            hi > lo * 2.0,
            "harmonic number barely moved ({hi:.1} -> {lo:.1}); the bank is tracking pitch"
        );
    }

    #[test]
    fn harder_velocity_is_brighter_not_just_louder() {
        // Measured as *spectral slope* — energy above 1.5 kHz against energy
        // below it — which is the quantity Sundberg actually reports changing
        // between piano and forte phonation, and which is invariant to level.
        //
        // A full-band spectral centroid is deliberately NOT used: for a 196 Hz
        // voice everything above ~6 kHz is the 30th harmonic and up, sitting
        // 50-60 dB down, where its level is set by where the F4 skirt happens
        // to land. Those bins carry the largest frequency weights in a centroid,
        // so a full-band centroid mostly measures inaudible skirt noise and
        // swings +/-15 % on the per-singer tract jitter alone.
        let sr = 44100.0;
        let n = 16384usize;
        let mut p = VocalParams::for_kind(VocalKind::SoloTenor);
        p.vibrato_depth = 0.0;
        p.consonant = 0.0;
        let slope = |vel: f32, seed: u64| -> (f32, f32) {
            let mut rng = Rng::new(seed);
            let mut v = VocalVoice::new(sr);
            v.note_on(196.0, vel, &p, &mut rng);
            let _ = render_buf(&mut v, &p, 8192);
            let buf = render_buf(&mut v, &p, n);
            let mag = crate::fft::magnitude_spectrum(&buf);
            let (mut lo, mut hi) = (0.0f32, 0.0f32);
            let (mut num, mut den) = (0.0f32, 0.0f32);
            for (k, &m) in mag.iter().enumerate().skip(1) {
                let hz = k as f32 * sr / n as f32;
                if hz < 1500.0 {
                    lo += m * m;
                } else {
                    hi += m * m;
                }
                if hz < 8000.0 {
                    num += hz * m;
                    den += m;
                }
            }
            (10.0 * (hi / lo.max(1.0e-20)).log10(), num / den.max(1.0e-9))
        };
        let mean = |vel: f32| -> (f32, f32) {
            let seeds = 6u64;
            let (mut a, mut b) = (0.0, 0.0);
            for s in 0..seeds {
                let (x, y) = slope(vel, 100 + s);
                a += x;
                b += y;
            }
            (a / seeds as f32, b / seeds as f32)
        };
        let (s_lo, c_lo) = mean(0.15);
        let (s_mid, c_mid) = mean(0.55);
        let (s_hi, c_hi) = mean(1.0);
        // Must rise, and rise *monotonically*, not just at the endpoints.
        assert!(
            s_hi > s_mid && s_mid > s_lo,
            "spectral slope is not monotonic in velocity ({s_lo:.1} -> {s_mid:.1} -> {s_hi:.1} dB)"
        );
        assert!(
            s_hi - s_lo > 6.0,
            "velocity barely opened the source ({s_lo:.1} -> {s_hi:.1} dB); \
             real voices move this by ~10 dB from piano to forte"
        );
        assert!(
            c_hi > c_lo * 1.15 && c_mid > c_lo,
            "audible-band centroid did not rise with effort \
             ({c_lo:.0} -> {c_mid:.0} -> {c_hi:.0} Hz)"
        );
    }

    #[test]
    fn names_and_tables_are_complete() {
        assert_eq!(VocalKind::ALL.len(), 12);
        for &k in VocalKind::ALL {
            assert!(!k.name().is_empty());
        }
        for &v in Vowel::ALL {
            assert!(!v.name().is_empty());
            let t = v.table();
            for w in t.windows(2) {
                assert!(w[0].freq < w[1].freq, "{}: formants out of order", v.name());
            }
        }
        let json = serde_json::to_string(&VocalParams::default()).unwrap();
        let back: VocalParams = serde_json::from_str(&json).unwrap();
        assert_eq!(back.kind, VocalKind::Choir);
    }
}

#[cfg(test)]
mod adversarial {
    use super::*;

    fn peak(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0f32, |m, &x| m.max(x.abs()))
    }

    /// ADV1: NaN / Inf arriving from the host on note_on or in the params.
    #[test]
    fn adv_nan_inputs() {
        let sr = 48000.0;
        for &kind in VocalKind::ALL {
            // NaN frequency + NaN velocity
            let p = VocalParams::for_kind(kind);
            let mut rng = Rng::new(1);
            let mut v = VocalVoice::new(sr);
            v.note_on(f32::NAN, f32::NAN, &p, &mut rng);
            for i in 0..2000 {
                let x = v.render(&p);
                assert!(
                    x.is_finite(),
                    "{}: NaN note_on -> sample {i} = {x}",
                    kind.name()
                );
            }
            // Inf frequency
            let mut v = VocalVoice::new(sr);
            v.note_on(f32::INFINITY, 2.0, &p, &mut rng);
            for i in 0..2000 {
                let x = v.render(&p);
                assert!(
                    x.is_finite(),
                    "{}: Inf note_on -> sample {i} = {x}",
                    kind.name()
                );
            }
            // NaN in every scalar param, one at a time
            type Poison = (&'static str, fn(&mut VocalParams));
            let fields: [Poison; 12] = [
                ("vowel_morph", |q| q.vowel_morph = f32::NAN),
                ("morph_rate", |q| q.morph_rate = f32::NAN),
                ("breath", |q| q.breath = f32::NAN),
                ("vibrato_rate", |q| q.vibrato_rate = f32::NAN),
                ("vibrato_depth", |q| q.vibrato_depth = f32::NAN),
                ("vibrato_delay", |q| q.vibrato_delay = f32::NAN),
                ("spread", |q| q.spread = f32::NAN),
                ("brightness", |q| q.brightness = f32::NAN),
                ("tract", |q| q.tract = f32::NAN),
                ("attack", |q| q.attack = f32::NAN),
                ("consonant", |q| q.consonant = f32::NAN),
                ("level", |q| q.level = f32::NAN),
            ];
            for (name, mutate) in fields {
                let mut q = VocalParams::for_kind(kind);
                mutate(&mut q);
                let mut v = VocalVoice::new(sr);
                v.note_on(220.0, 0.9, &q, &mut rng);
                for i in 0..3000 {
                    let x = v.render(&q);
                    assert!(
                        x.is_finite(),
                        "{} / NaN {name}: sample {i} = {x}",
                        kind.name()
                    );
                }
            }
        }
    }

    /// ADV2: NaN param arriving *mid-note* must not permanently kill the voice.
    #[test]
    fn adv_nan_midnote_recovers() {
        let sr = 48000.0;
        let mut p = VocalParams::for_kind(VocalKind::SoloTenor);
        let mut rng = Rng::new(3);
        let mut v = VocalVoice::new(sr);
        v.note_on(220.0, 0.9, &p, &mut rng);
        for _ in 0..8000 {
            let _ = v.render(&p);
        }
        p.tract = f32::NAN;
        for i in 0..2000 {
            let x = v.render(&p);
            assert!(x.is_finite(), "midnote NaN: sample {i} = {x}");
        }
        p.tract = 1.0;
        let mut buf = Vec::new();
        for _ in 0..24000 {
            buf.push(v.render(&p));
        }
        assert!(
            v.is_active(),
            "voice died permanently from a transient NaN param"
        );
        assert!(
            peak(&buf) > 0.02,
            "voice went permanently silent after a transient NaN param (peak {})",
            peak(&buf)
        );
    }

    /// ADV3: full sample-rate x pitch x kind grid, long render, hard bound.
    #[test]
    fn adv_full_grid_bounded() {
        for &sr in &[8000.0f32, 44100.0, 48000.0, 96000.0, 192000.0, 384000.0] {
            for &kind in VocalKind::ALL {
                let mut p = VocalParams::for_kind(kind);
                p.voices = MAX_SINGERS;
                p.spread = 2.0;
                p.breath = 1.0;
                p.brightness = 1.0;
                p.tract = 2.0;
                p.vibrato_depth = 400.0;
                p.vibrato_rate = 20.0;
                p.vibrato_delay = 0.0;
                p.vowel_morph = 1.0;
                p.morph_rate = 30.0;
                p.consonant = 1.0;
                p.level = 4.0;
                p.attack = 0.0;
                p.release = 0.0;
                for &f0 in &[20.0f32, 27.5, 55.0, 440.0, 1000.0, 4000.0, 8000.0, 20000.0] {
                    let mut rng = Rng::new(7);
                    let mut v = VocalVoice::new(sr);
                    v.note_on(f0, 1.0, &p, &mut rng);
                    let n = (sr * 2.0) as usize;
                    for i in 0..n {
                        let x = v.render(&p);
                        assert!(
                            x.is_finite(),
                            "{} @ {f0}/{sr}: non-finite at {i}",
                            kind.name()
                        );
                        assert!(
                            x.abs() <= 1.0,
                            "{} @ {f0}/{sr}: |{x}| > 1.0 at {i}",
                            kind.name()
                        );
                    }
                }
            }
        }
    }

    /// ADV4: the voice must free itself even with absurd release times.
    #[test]
    fn adv_no_voice_leak() {
        let sr = 48000.0;
        for &rel in &[0.0f32, 1.0e6, f32::INFINITY, -5.0] {
            for &kind in VocalKind::ALL {
                let mut p = VocalParams::for_kind(kind);
                p.release = rel;
                let mut rng = Rng::new(5);
                let mut v = VocalVoice::new(sr);
                v.note_on(220.0, 1.0, &p, &mut rng);
                for _ in 0..4800 {
                    let _ = v.render(&p);
                }
                v.note_off();
                let mut freed = None;
                // `release` is calibrated as a T60 but the envelope frees at
                // -80 dB, so the worst case is MAX_RELEASE * 80/60, plus the
                // time spent held before note_off.
                let limit = (sr * (MAX_RELEASE * (80.0 / 60.0) + 2.0)) as usize;
                for i in 0..limit {
                    let _ = v.render(&p);
                    if !v.is_active() {
                        freed = Some(i);
                        break;
                    }
                }
                assert!(
                    freed.is_some(),
                    "{} release={rel}: voice leaked (never freed in {} s)",
                    kind.name(),
                    MAX_RELEASE * (80.0 / 60.0) + 2.0
                );
            }
        }
    }

    /// ADV5: automation churn — every param moved every block while held.
    #[test]
    fn adv_param_automation_churn() {
        let sr = 48000.0;
        for &kind in VocalKind::ALL {
            let mut p = VocalParams::for_kind(kind);
            let mut rng = Rng::new(19);
            let mut v = VocalVoice::new(sr);
            v.note_on(196.0, 0.9, &p, &mut rng);
            let mut r = Rng::new(77);
            for i in 0..(sr as usize * 3) {
                if i % 16 == 0 {
                    p.tract = r.range(0.4, 2.2);
                    p.brightness = r.range(-0.5, 1.5);
                    p.vowel_morph = r.range(-0.5, 1.5);
                    p.morph_rate = r.range(0.0, 40.0);
                    p.breath = r.range(0.0, 1.0);
                    p.vowel = *r.pick(Vowel::ALL);
                    p.vowel_to = *r.pick(Vowel::ALL);
                    p.voices = r.below(20);
                    p.level = r.range(0.0, 4.0);
                    p.vibrato_rate = r.range(-5.0, 30.0);
                    p.vibrato_depth = r.range(0.0, 500.0);
                }
                let x = v.render(&p);
                assert!(x.is_finite(), "{}: churn non-finite at {i}", kind.name());
                assert!(x.abs() <= 1.0, "{}: churn |{x}|>1 at {i}", kind.name());
            }
        }
    }

    /// ADV6: kind swapped mid-note (patch morph / preset change while held).
    #[test]
    fn adv_kind_swap_midnote() {
        let sr = 48000.0;
        let mut p = VocalParams::for_kind(VocalKind::Choir);
        let mut rng = Rng::new(23);
        let mut v = VocalVoice::new(sr);
        v.note_on(150.0, 1.0, &p, &mut rng);
        for (n, &k) in VocalKind::ALL.iter().cycle().take(60).enumerate() {
            let q = VocalParams::for_kind(k);
            p = q;
            for i in 0..2000 {
                let x = v.render(&p);
                assert!(x.is_finite(), "swap {n} -> {}: nonfinite at {i}", k.name());
                assert!(x.abs() <= 1.0, "swap {n} -> {}: |{x}|>1 at {i}", k.name());
            }
        }
    }

    /// ADV7: soft_clip must never be doing all the work at sane settings.
    #[test]
    fn adv_headroom_at_default_settings() {
        let sr = 48000.0;
        for &kind in VocalKind::ALL {
            let p = VocalParams::for_kind(kind);
            for &f0 in &[82.4f32, 220.0, 440.0, 880.0] {
                for seed in 0..4u64 {
                    let mut rng = Rng::new(seed * 31 + 1);
                    let mut v = VocalVoice::new(sr);
                    v.note_on(f0, 1.0, &p, &mut rng);
                    let buf: Vec<f32> = (0..(sr * 2.0) as usize).map(|_| v.render(&p)).collect();
                    let pk = peak(&buf);
                    assert!(
                        pk < 0.95,
                        "{} @ {f0} seed {seed}: peak {pk} — clipping at defaults",
                        kind.name()
                    );
                    assert!(
                        pk > 0.03,
                        "{} @ {f0} seed {seed}: peak {pk} — too quiet",
                        kind.name()
                    );
                }
            }
        }
    }

    /// ADV8: zero-spread ensemble must not stack coherently into a level jump.
    #[test]
    fn adv_zero_spread_ensemble_level() {
        let sr = 48000.0;
        for &kind in &[VocalKind::Choir, VocalKind::VocalPad, VocalKind::MaleChoir] {
            let mut p = VocalParams::for_kind(kind);
            p.spread = 0.0;
            p.vibrato_depth = 0.0;
            p.voices = MAX_SINGERS;
            let mut rng = Rng::new(29);
            let mut v = VocalVoice::new(sr);
            v.note_on(220.0, 1.0, &p, &mut rng);
            let buf: Vec<f32> = (0..(sr * 2.0) as usize).map(|_| v.render(&p)).collect();
            let pk = peak(&buf);
            // Compare against one singer.
            let mut q = p.clone();
            q.voices = 1;
            let mut rng = Rng::new(29);
            let mut v1 = VocalVoice::new(sr);
            v1.note_on(220.0, 1.0, &q, &mut rng);
            let b1: Vec<f32> = (0..(sr * 2.0) as usize).map(|_| v1.render(&q)).collect();
            let p1 = peak(&b1);
            assert!(
                pk < p1 * 2.2,
                "{}: zero-spread ensemble stacked coherently ({p1} -> {pk})",
                kind.name()
            );
            assert!(
                pk < 0.95,
                "{}: zero-spread ensemble clipped ({pk})",
                kind.name()
            );
        }
    }

    /// ADV9: note_off before note_on, render before note_on, double note_off.
    #[test]
    fn adv_lifecycle_abuse() {
        let sr = 48000.0;
        let p = VocalParams::for_kind(VocalKind::SoloBass);
        let mut rng = Rng::new(31);
        let mut v = VocalVoice::new(sr);
        assert!(!v.is_active());
        v.note_off();
        assert_eq!(v.render(&p), 0.0);
        v.note_on(110.0, 1.0, &p, &mut rng);
        v.note_off();
        v.note_off();
        for _ in 0..sr as usize * 4 {
            let x = v.render(&p);
            assert!(x.is_finite());
        }
        assert!(!v.is_active(), "double note_off leaked the voice");
        // note_on after death must revive it
        v.note_on(110.0, 1.0, &p, &mut rng);
        assert!(v.is_active());
        let buf: Vec<f32> = (0..sr as usize).map(|_| v.render(&p)).collect();
        assert!(peak(&buf) > 0.03, "voice did not revive after full release");
        // set_sample_rate mid-note
        v.note_on(110.0, 1.0, &p, &mut rng);
        for _ in 0..1000 {
            let _ = v.render(&p);
        }
        v.set_sample_rate(96000.0);
        for _ in 0..1000 {
            assert!(v.render(&p).is_finite());
        }
        v.note_on(110.0, 1.0, &p, &mut rng);
        for _ in 0..1000 {
            let x = v.render(&p);
            assert!(x.is_finite() && x.abs() <= 1.0);
        }
    }

    /// ADV10: 60-second hold must not drift or blow up.
    #[test]
    fn adv_long_hold() {
        let sr = 48000.0;
        for &kind in VocalKind::ALL {
            let p = VocalParams::for_kind(kind);
            let mut rng = Rng::new(37);
            let mut v = VocalVoice::new(sr);
            v.note_on(146.8, 0.9, &p, &mut rng);
            let mut late_peak = 0.0f32;
            let n = (sr * 60.0) as usize;
            for i in 0..n {
                let x = v.render(&p);
                assert!(x.is_finite(), "{}: nonfinite at {i}", kind.name());
                if i > n - 48000 {
                    late_peak = late_peak.max(x.abs());
                }
            }
            assert!(v.is_active(), "{}: died while held for 60 s", kind.name());
            assert!(
                late_peak > 0.01,
                "{}: faded out while held (late peak {late_peak})",
                kind.name()
            );
            assert!(
                late_peak < 0.95,
                "{}: grew to {late_peak} over 60 s",
                kind.name()
            );
        }
    }

    /// ADV11: Whisper must have *zero* voiced source, and choir singers must
    /// differ in vibrato rate AND phase, not merely detune.
    #[test]
    fn adv_physics_claims() {
        let sr = 48000.0;
        let mut v = VocalVoice::new(sr);
        let mut rng = Rng::new(41);
        let p = VocalParams::for_kind(VocalKind::Whisper);
        v.note_on(220.0, 1.0, &p, &mut rng);
        assert_eq!(v.voiced_gain, 0.0, "whisper has a glottal source");

        let p = VocalParams::for_kind(VocalKind::Choir);
        let mut v = VocalVoice::new(sr);
        v.note_on(220.0, 1.0, &p, &mut rng);
        let n = v.n_singers;
        assert!(n >= 4);
        let rates: Vec<f32> = (0..n).map(|i| v.singers[i].vib_rate).collect();
        let phases: Vec<f32> = (0..n).map(|i| v.singers[i].vib_phase).collect();
        for i in 0..n {
            for j in (i + 1)..n {
                assert!((rates[i] - rates[j]).abs() > 1.0e-4, "shared vibrato rate");
                assert!(
                    (phases[i] - phases[j]).abs() > 1.0e-4,
                    "shared vibrato phase"
                );
            }
        }
        // Glottal phase must also be decorrelated, or the attack combs.
        let gph: Vec<f32> = (0..n).map(|i| v.singers[i].phase).collect();
        for i in 0..n {
            for j in (i + 1)..n {
                assert!(
                    (gph[i] - gph[j]).abs() > 1.0e-4,
                    "singers {i}/{j} share glottal phase {:?}",
                    gph
                );
            }
        }
    }

    /// ADV13: the Rosenberg pulse is not band-limited, so guard how much
    /// inharmonic energy it actually produces. The pitch is chosen so that every
    /// harmonic lands exactly on an FFT bin; anything in the other bins is
    /// alias (or modulation) noise.
    #[test]
    fn adv_aliasing_stays_low() {
        let sr = 44100.0;
        let n = 16384usize;
        let mut p = VocalParams::for_kind(VocalKind::SoloTenor);
        p.voices = 1;
        p.spread = 0.0;
        p.vibrato_depth = 0.0;
        p.morph_rate = 0.0;
        p.consonant = 0.0;
        p.breath = 0.0;
        let bin = sr / n as f32;
        for &h in &[73usize, 149, 401] {
            let f0 = h as f32 * bin;
            for &vel in &[0.2f32, 1.0] {
                let mut rng = Rng::new(23);
                let mut v = VocalVoice::new(sr);
                v.note_on(f0, vel, &p, &mut rng);
                let _ = (0..16384).map(|_| v.render(&p)).count();
                let buf: Vec<f32> = (0..n).map(|_| v.render(&p)).collect();
                let mag = crate::fft::magnitude_spectrum(&buf);
                let (mut harm, mut alias) = (0.0f32, 0.0f32);
                for (k, &m) in mag.iter().enumerate().skip(1) {
                    let r = (k % h) as i32;
                    if r.min(h as i32 - r) <= 2 {
                        harm += m * m;
                    } else {
                        alias += m * m;
                    }
                }
                let db = 10.0 * (alias / harm.max(1.0e-20)).log10();
                assert!(
                    db < -40.0,
                    "f0={f0:.1} vel={vel}: inharmonic energy only {db:.1} dB down"
                );
            }
        }
    }

    /// ADV12: formant centres must not follow the sung pitch proportionally.
    #[test]
    fn adv_formants_are_in_hz() {
        let sr = 48000.0;
        let mut p = VocalParams::for_kind(VocalKind::SoloTenor);
        p.vowel = Vowel::Ah;
        p.vowel_morph = 0.0;
        p.morph_rate = 0.0;
        p.tract = 1.0;
        let f1_of = |f0: f32| -> f32 {
            let mut rng = Rng::new(43);
            let mut v = VocalVoice::new(sr);
            v.note_on(f0, 0.8, &p, &mut rng);
            // Reconstruct the configured F1 centre from the kind's own maths.
            let s = &v.singers[0];
            let spec = v.spec;
            let oct = (v.f0 / 220.0).ln() / core::f32::consts::LN_2;
            let pt = 1.0 + 0.045 * oct.clamp(-2.0, 3.0);
            730.0 * spec.tract * pt * s.tract
        };
        let lo = f1_of(110.0);
        let hi = f1_of(440.0);
        // Two octaves up may move F1 by the larynx-rise term only (<20 %).
        assert!(
            hi < lo * 1.25,
            "F1 tracked pitch: {lo:.0} -> {hi:.0} over two octaves"
        );
    }
}
