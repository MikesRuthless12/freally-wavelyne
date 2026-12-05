//! Bowed-string synthesis: violin, viola, cello, double bass, erhu, fiddle and
//! multi-player string ensembles.
//!
//! # Why this is not "a saw through a filter"
//!
//! A bowed string locks into *Helmholtz motion*: a single kink travels around
//! the string, so the force the string exerts on the bridge is very nearly an
//! ideal sawtooth. That much a wavetable can fake. What it cannot fake is
//! everything wrapped around it, and that is what the ear actually listens to:
//!
//! 1. **The bowing point puts a comb in the spectrum.** The kink passes the bow
//!    once per period, splitting the string into segments of length `beta` and
//!    `1 - beta`, and the partial reflection there weights harmonic `n` by
//!    `|1 - k*exp(-i*2*pi*n*beta)|` (the familiar `2|sin(n*pi*beta)|` is the
//!    `k = 1` case). Bowing near the bridge (small `beta`, *sul ponticello*)
//!    pushes the first notch far up and starves the fundamental: thin and
//!    glassy. Bowing over the fingerboard (`beta ~ 0.25`, *sul tasto*) dips the
//!    4th harmonic and leaves a fat fundamental. We get this by subtracting a
//!    phase-shifted copy of the same band-limited sawtooth — no delay line, and
//!    the comb tracks vibrato for free because it is defined in phase, not time.
//!
//! 2. **The body is fixed and the pitch moves through it.** Violin family
//!    resonances (A0 air, B1- / B1+ corpus, the bridge hill) do not transpose
//!    with the played note. That is *the* cue that says "wooden box" instead of
//!    "oscillator". It also gives vibrato its characteristic amplitude
//!    shimmer for free: sweeping partials across fixed peaks is amplitude
//!    modulation, and it is why real vibrato sounds alive and LFO-on-pitch does
//!    not.
//!
//! 3. **The bow takes time to catch.** Attacks are a slow, noisy capture, not a
//!    click, and the noise is loudest exactly during that capture.
//!
//! 4. **Vibrato arrives late.** Players settle the note first, then widen it
//!    over a few hundred milliseconds. Instant vibrato reads as synthetic more
//!    than almost any other single detail.
//!
//! Approach used: **(b), a driven spectral model** — band-limited Helmholtz
//! source, bow-position comb, bow-force-dependent corner rounding, correlated
//! bow noise, fixed body resonance bank. It is unconditionally stable (the only
//! recursions are fixed biquads and one-poles; there is no feedback path around
//! the nonlinearity) which matters more than the last few percent of realism a
//! friction-model waveguide might buy.

use crate::resonator::{Biquad, BodyFilter, BodyPeak, OnePole};
use crate::rng::Rng;
use core::f32::consts::PI;

/// Hard ceiling on layered players; ensemble kinds index into this.
const MAX_PLAYERS: usize = 12;
/// Control-rate decimation for coefficient updates (power of two).
const CTRL_INTERVAL: u32 = 32;
/// Cents -> multiplicative detune, small-signal (error < 0.1% below 100 cents).
const CENT: f32 = 0.000_577_6;
/// Strength of the bow-point reflection that forms the bow-position comb.
const BOW_REFLECT: f32 = 0.8;
/// Level at which a released voice is considered free (-74 dB).
const FREE_LEVEL: f32 = 2.0e-4;
/// Flush-to-zero threshold for the one decaying scalar that would otherwise
/// spend the rest of a sustained note in the subnormal range.
const DENORM: f32 = 1.0e-20;

/// NaN/Inf-proof clamp. `f32::clamp` *propagates* NaN (`NaN < lo` and
/// `NaN > hi` are both false), so one non-finite parameter — a host automation
/// glitch, a corrupt preset, a divide-by-zero upstream in a mod matrix — would
/// otherwise reach a biquad coefficient and poison the voice permanently.
/// Non-finite input falls back to `dflt`. Mirrors `vocal::cl`.
#[inline]
fn cl(x: f32, lo: f32, hi: f32, dflt: f32) -> f32 {
    if x.is_finite() {
        x.clamp(lo, hi)
    } else {
        dflt
    }
}

// ---------------------------------------------------------------------------
// Body resonance data
// ---------------------------------------------------------------------------
//
// Violin figures are the classical "signature modes" reported by Dünnwald,
// Jansson and Bissinger across large instrument surveys: A0 (the Helmholtz air
// resonance of the enclosed cavity venting through the f-holes) at 270-290 Hz,
// CBR (corpus bending) near 405 Hz, and the two strong corpus modes B1- and B1+
// at roughly 460 Hz and 530-550 Hz. Above them sits the broad "bridge hill",
// a 2-3 kHz shelf produced by the bridge's own rocking resonance loading the
// top plate; it is what makes a violin brilliant rather than merely bright.
// Dünnwald also found that good instruments have a relative *dip* in the
// 700-1000 Hz region — too much there reads as nasal.
//
// The lower members are the same structure scaled by body size. Published
// averages: viola A0 ~ 220-235 Hz with corpus modes near 350/420-480 Hz; cello
// A0 ~ 95-105 Hz with corpus modes near 180 and 220-235 Hz and a bridge hill
// nearer 1-1.5 kHz; double bass A0 ~ 55-62 Hz with corpus activity through
// 70-200 Hz and its hill under 1 kHz.

static VIOLIN_BODY: [BodyPeak; 7] = [
    BodyPeak {
        freq: 276.0,
        q: 9.0,
        gain_db: 8.0,
    }, // A0 air (Helmholtz) resonance
    BodyPeak {
        freq: 405.0,
        q: 13.0,
        gain_db: 3.5,
    }, // CBR corpus bending
    BodyPeak {
        freq: 460.0,
        q: 10.0,
        gain_db: 7.0,
    }, // B1- signature mode
    BodyPeak {
        freq: 540.0,
        q: 9.0,
        gain_db: 8.0,
    }, // B1+ signature mode
    BodyPeak {
        freq: 850.0,
        q: 2.2,
        gain_db: -3.5,
    }, // Dünnwald "nasality" dip
    BodyPeak {
        freq: 2400.0,
        q: 1.1,
        gain_db: 7.0,
    }, // bridge hill
    BodyPeak {
        freq: 4200.0,
        q: 1.4,
        gain_db: -5.0,
    }, // radiation rolloff above the hill
];

static VIOLA_BODY: [BodyPeak; 6] = [
    BodyPeak {
        freq: 228.0,
        q: 9.0,
        gain_db: 8.0,
    },
    BodyPeak {
        freq: 350.0,
        q: 12.0,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 415.0,
        q: 10.0,
        gain_db: 7.5,
    },
    BodyPeak {
        freq: 490.0,
        q: 9.0,
        gain_db: 6.5,
    },
    BodyPeak {
        freq: 1850.0,
        q: 1.1,
        gain_db: 6.0,
    }, // bridge hill, ~a fourth below violin
    BodyPeak {
        freq: 3400.0,
        q: 1.4,
        gain_db: -5.0,
    },
];

static CELLO_BODY: [BodyPeak; 7] = [
    BodyPeak {
        freq: 101.0,
        q: 8.0,
        gain_db: 8.5,
    }, // A0 air
    BodyPeak {
        freq: 180.0,
        q: 10.0,
        gain_db: 7.0,
    }, // B1-
    BodyPeak {
        freq: 228.0,
        q: 9.0,
        gain_db: 7.5,
    }, // B1+
    // Above the corpus cluster a cello's response is a dense forest of modes,
    // not one resonance — model it broad rather than as a narrow peak.
    BodyPeak {
        freq: 320.0,
        q: 1.6,
        gain_db: 2.5,
    },
    BodyPeak {
        freq: 700.0,
        q: 1.8,
        gain_db: -3.5,
    },
    BodyPeak {
        freq: 1250.0,
        q: 1.0,
        gain_db: 6.0,
    }, // bridge hill
    BodyPeak {
        freq: 2600.0,
        q: 1.3,
        gain_db: -5.0,
    },
];

static BASS_BODY: [BodyPeak; 6] = [
    BodyPeak {
        freq: 58.0,
        q: 7.0,
        gain_db: 8.0,
    }, // A0 air
    BodyPeak {
        freq: 78.0,
        q: 8.0,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 122.0,
        q: 8.0,
        gain_db: 6.5,
    },
    BodyPeak {
        freq: 195.0,
        q: 6.0,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 780.0,
        q: 1.0,
        gain_db: 5.0,
    }, // bridge hill
    BodyPeak {
        freq: 1800.0,
        q: 1.2,
        gain_db: -6.0,
    },
];

// The erhu radiates through a snakeskin membrane stretched over a small
// hexagonal tube, not a plate-and-cavity box. That gives it a tube air
// resonance in the mid 400s, a strong membrane mode around 1.1-1.3 kHz, and
// pronounced upper formants near 2.5 kHz — the source of its nasal, voice-like
// timbre. Its low end is thin because the resonator is tiny.
static ERHU_BODY: [BodyPeak; 6] = [
    BodyPeak {
        freq: 300.0,
        q: 1.2,
        gain_db: -5.0,
    }, // little radiating area down low
    BodyPeak {
        freq: 480.0,
        q: 6.0,
        gain_db: 6.0,
    }, // tube air resonance
    BodyPeak {
        freq: 1180.0,
        q: 3.5,
        gain_db: 8.5,
    }, // snakeskin membrane mode
    BodyPeak {
        freq: 1900.0,
        q: 3.0,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 2600.0,
        q: 2.0,
        gain_db: 6.0,
    }, // nasal formant
    BodyPeak {
        freq: 4500.0,
        q: 1.3,
        gain_db: -5.0,
    },
];

// Fiddle: the same box, but steel strings, a flatter bridge and a harder attack
// push energy into the presence region and away from the deep air resonance.
static FIDDLE_BODY: [BodyPeak; 6] = [
    BodyPeak {
        freq: 276.0,
        q: 9.0,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 470.0,
        q: 9.0,
        gain_db: 7.0,
    },
    BodyPeak {
        freq: 545.0,
        q: 8.0,
        gain_db: 7.0,
    },
    BodyPeak {
        freq: 900.0,
        q: 1.5,
        gain_db: -2.5,
    },
    BodyPeak {
        freq: 2700.0,
        q: 1.0,
        gain_db: 8.0,
    }, // hotter bridge hill = steel bite
    BodyPeak {
        freq: 4800.0,
        q: 1.4,
        gain_db: -3.0,
    },
];

// A section is many boxes at once; averaging their responses broadens every
// peak and flattens the extremes, and the range spans cello through violin.
static SOLO_BODY: [BodyPeak; 6] = [
    BodyPeak {
        freq: 260.0,
        q: 6.0,
        gain_db: 6.5,
    },
    BodyPeak {
        freq: 450.0,
        q: 7.0,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 540.0,
        q: 6.0,
        gain_db: 5.5,
    },
    BodyPeak {
        freq: 900.0,
        q: 1.5,
        gain_db: -3.0,
    },
    BodyPeak {
        freq: 2300.0,
        q: 1.0,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 4200.0,
        q: 1.3,
        gain_db: -4.5,
    },
];

static SECTION_BODY: [BodyPeak; 6] = [
    BodyPeak {
        freq: 115.0,
        q: 3.0,
        gain_db: 4.5,
    }, // cello/bass desks underneath
    BodyPeak {
        freq: 265.0,
        q: 3.5,
        gain_db: 5.5,
    },
    BodyPeak {
        freq: 460.0,
        q: 3.5,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 900.0,
        q: 1.3,
        gain_db: -3.0,
    },
    BodyPeak {
        freq: 1900.0,
        q: 0.9,
        gain_db: 5.0,
    }, // ensemble-averaged bridge hill
    BodyPeak {
        freq: 4000.0,
        q: 1.2,
        gain_db: -4.5,
    },
];

/// Fixed per-instrument character that the shared voice switches between.
struct KindSpec {
    body: &'static [BodyPeak],
    /// Scales how many harmonics survive the rounded Helmholtz corner.
    harm: f32,
    /// Absolute brightness ceiling in Hz — real radiation stops somewhere.
    ceiling: f32,
    /// Bow-noise trim.
    noise: f32,
    /// Rumble / DC highpass corner.
    hp: f32,
    /// Output trim, tuned so a mezzo-forte note lands near -6 dBFS.
    gain: f32,
    /// Bias on the bow-position mapping (erhu plays close to the bridge).
    beta_bias: f32,
    /// Per-kind vibrato width scale — lower instruments use wider cents.
    vib_scale: f32,
    /// Depth of the **amplitude** tremolo carried on the vibrato LFO, 0..1.
    ///
    /// ⛔⛔ **A BOWED STRING'S VIBRATO IS NOT ONLY PITCH EITHER.** The voice
    /// modulated pitch by `vibrato_depth` in cents and nothing else, and the
    /// only amplitude movement in the whole engine was a fixed `1.0 + 0.045 *
    /// trem` bow-hand tremble — ±4.5%, IDENTICAL FOR ALL EIGHT KINDS. Measured,
    /// a held note came back between **1.2% and 5.3%** against a recorded
    /// **15-22%**, and no vibrato width could fix it: the erhu carries the
    /// widest pitch vibrato in the family, 46 cents, and measured **2.7%**.
    ///
    /// ▶ Pitch vibrato only becomes loudness through the body's slope, and a
    /// real player's arm weight changes with the gesture. This is the same fix
    /// `reed::Spec::tremolo_default` records for the free reeds, applied the
    /// same way — a quarter turn behind the pitch, so it reads as a player
    /// rather than as one effect.
    vib_tremolo: f32,
    /// Release scale: bigger boxes ring longer after the bow lifts.
    release: f32,
    /// True for the layered ensemble kinds.
    ensemble: bool,
}

static SPECS: [KindSpec; 8] = [
    // Violin
    KindSpec {
        body: &VIOLIN_BODY,
        harm: 1.0,
        ceiling: 11000.0,
        noise: 1.0,
        hp: 90.0,
        gain: 0.30,
        beta_bias: 0.0,
        vib_scale: 1.0,
        vib_tremolo: 0.28,
        release: 1.0,
        ensemble: false,
    },
    // Viola
    KindSpec {
        body: &VIOLA_BODY,
        harm: 0.92,
        ceiling: 9500.0,
        noise: 1.05,
        hp: 60.0,
        gain: 0.30,
        beta_bias: 0.005,
        vib_scale: 1.1,
        vib_tremolo: 0.26,
        release: 1.1,
        ensemble: false,
    },
    // Cello
    KindSpec {
        body: &CELLO_BODY,
        harm: 0.95,
        ceiling: 8000.0,
        noise: 1.1,
        hp: 35.0,
        gain: 0.28,
        beta_bias: 0.01,
        vib_scale: 1.3,
        vib_tremolo: 0.26,
        release: 1.25,
        ensemble: false,
    },
    // DoubleBass
    KindSpec {
        body: &BASS_BODY,
        harm: 0.85,
        ceiling: 5000.0,
        noise: 1.3,
        hp: 22.0,
        gain: 0.26,
        beta_bias: 0.02,
        vib_scale: 1.5,
        vib_tremolo: 0.18,
        release: 1.4,
        ensemble: false,
    },
    // Erhu
    KindSpec {
        body: &ERHU_BODY,
        harm: 1.25,
        ceiling: 12000.0,
        noise: 0.9,
        hp: 130.0,
        gain: 0.30,
        beta_bias: -0.02,
        vib_scale: 1.6,
        vib_tremolo: 0.31,
        release: 0.8,
        ensemble: false,
    },
    // Fiddle
    KindSpec {
        body: &FIDDLE_BODY,
        harm: 1.15,
        ceiling: 12000.0,
        noise: 1.15,
        hp: 90.0,
        gain: 0.30,
        beta_bias: -0.01,
        vib_scale: 0.55,
        vib_tremolo: 0.27,
        release: 0.85,
        ensemble: false,
    },
    // SoloStrings
    KindSpec {
        body: &SOLO_BODY,
        harm: 0.95,
        ceiling: 10000.0,
        noise: 0.85,
        hp: 60.0,
        gain: 0.28,
        beta_bias: 0.01,
        vib_scale: 1.0,
        vib_tremolo: 0.24,
        release: 1.15,
        ensemble: true,
    },
    // StringSection
    KindSpec {
        body: &SECTION_BODY,
        harm: 0.85,
        ceiling: 9000.0,
        noise: 0.7,
        hp: 35.0,
        gain: 0.26,
        beta_bias: 0.02,
        vib_scale: 0.8,
        vib_tremolo: 0.19,
        release: 1.35,
        ensemble: true,
    },
];

/// The bowed instruments this module covers.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BowedKind {
    Violin,
    Viola,
    Cello,
    DoubleBass,
    Erhu,
    Fiddle,
    SoloStrings,
    StringSection,
}

impl Default for BowedKind {
    fn default() -> Self {
        BowedKind::Violin
    }
}

impl BowedKind {
    pub const ALL: &'static [BowedKind] = &[
        BowedKind::Violin,
        BowedKind::Viola,
        BowedKind::Cello,
        BowedKind::DoubleBass,
        BowedKind::Erhu,
        BowedKind::Fiddle,
        BowedKind::SoloStrings,
        BowedKind::StringSection,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            BowedKind::Violin => "Violin",
            BowedKind::Viola => "Viola",
            BowedKind::Cello => "Cello",
            BowedKind::DoubleBass => "Double Bass",
            BowedKind::Erhu => "Erhu",
            BowedKind::Fiddle => "Fiddle",
            BowedKind::SoloStrings => "Solo Strings",
            BowedKind::StringSection => "String Section",
        }
    }

    /// Position in [`BowedKind::ALL`] — also the index into the prebuilt body banks.
    pub fn index(&self) -> usize {
        match self {
            BowedKind::Violin => 0,
            BowedKind::Viola => 1,
            BowedKind::Cello => 2,
            BowedKind::DoubleBass => 3,
            BowedKind::Erhu => 4,
            BowedKind::Fiddle => 5,
            BowedKind::SoloStrings => 6,
            BowedKind::StringSection => 7,
        }
    }

    fn spec(&self) -> &'static KindSpec {
        &SPECS[self.index()]
    }
}

/// Playing controls for [`BowedVoice`].
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BowedParams {
    pub kind: BowedKind,
    /// Bow force, 0..1. More force means a sharper Helmholtz corner, i.e. more
    /// surviving harmonics — the physical meaning of "digging in".
    pub bow_pressure: f32,
    /// Bow-bridge distance, 0..1. 0 = sul ponticello (thin, glassy),
    /// 1 = sul tasto (fat, flutey). Maps to `beta` in roughly 0.03..0.27.
    pub bow_position: f32,
    /// Amount of rosin/bow-hair noise mixed in, 0..2 (1 = natural).
    pub bow_noise: f32,
    /// Overall tone tilt, 0..1, on top of `bow_pressure`.
    pub brightness: f32,
    /// Vibrato rate in Hz. Human players sit at 5-7 Hz.
    pub vibrato_rate: f32,
    /// Vibrato width in cents (peak deviation). 20-40 is typical on violin.
    pub vibrato_depth: f32,
    /// Seconds before vibrato begins to widen in. Players never start with it.
    pub vibrato_delay: f32,
    /// Base bow-catch time in seconds; scaled shorter by velocity.
    pub attack: f32,
    /// Bow-lift time in seconds.
    pub release: f32,
    /// Player count for the ensemble kinds (Solo Strings uses about half).
    pub section_size: u8,
    /// Ensemble detune spread in cents (peak, symmetric).
    pub detune: f32,
    /// Per-note humanisation, 0..1: intonation, attack, vibrato and bow jitter.
    pub humanize: f32,
}

impl Default for BowedParams {
    fn default() -> Self {
        BowedParams {
            kind: BowedKind::Violin,
            bow_pressure: 0.5,
            bow_position: 0.35,
            bow_noise: 1.0,
            brightness: 0.5,
            vibrato_rate: 5.5,
            vibrato_depth: 22.0,
            vibrato_delay: 0.35,
            attack: 0.06,
            release: 0.18,
            section_size: 8,
            detune: 11.0,
            humanize: 0.6,
        }
    }
}

impl BowedParams {
    /// Sensible starting points for each instrument, as a **player** would set
    /// them up rather than as the box resonates.
    ///
    /// ⛔⛔ **THIS DID NOT EXIST, AND EIGHT INSTRUMENTS SHARED ONE PLAYER.**
    /// Every violin, viola, cello, double bass, erhu, fiddle, solo-string and
    /// section preset in the library was bowed with identical pressure, at an
    /// identical point on the string, with an identical 22-cent vibrato starting
    /// at an identical 0.35 s, and spoke in an identical 0.06 s. Only the body
    /// differed.
    ///
    /// ▶ That is audible as a family that sounds like one synthesiser patch
    /// filtered eight ways, and it is measurable: a recorded violin modulates
    /// **22%** across a held note and a recorded section **15%**, while every
    /// one of ours sat between **2.2% and 3.5%** — a spread so tight it could
    /// only be one setting.
    ///
    /// ⚠ **These are the instruments own habits.** A fiddler starts vibrato
    /// almost at once and digs in; an orchestral section starts late, wide and
    /// slow because twelve players never agree. A double bass takes three times
    /// as long to speak as a violin because the string is three times as heavy.
    pub fn for_kind(kind: BowedKind) -> Self {
        let (press, pos, noise, bright, rate, cents, delay, attack, release, size, detune, human) =
            match kind {
                BowedKind::Violin => (
                    0.52, 0.30, 0.55, 0.58, 6.0, 28.0, 0.22, 0.050, 0.16, 1, 0.0, 0.65,
                ),
                BowedKind::Viola => (
                    0.54, 0.32, 0.60, 0.48, 5.6, 26.0, 0.24, 0.062, 0.18, 1, 0.0, 0.65,
                ),
                BowedKind::Cello => (
                    0.56, 0.33, 0.60, 0.42, 5.2, 30.0, 0.26, 0.074, 0.20, 1, 0.0, 0.65,
                ),
                // A heavy string is slow to start and is played with a narrower,
                // slower vibrato.
                BowedKind::DoubleBass => (
                    0.60, 0.36, 0.70, 0.32, 4.6, 22.0, 0.30, 0.105, 0.26, 1, 0.0, 0.60,
                ),
                // No fingerboard, so the vibrato is wide and immediate — it is
                // the instrument's whole voice.
                BowedKind::Erhu => (
                    0.48, 0.26, 0.45, 0.62, 6.4, 46.0, 0.14, 0.050, 0.15, 1, 0.0, 0.72,
                ),
                // Digs in, starts vibrato at once, and the bow is not clean.
                BowedKind::Fiddle => (
                    0.60, 0.27, 0.78, 0.62, 5.8, 21.0, 0.10, 0.034, 0.12, 1, 0.0, 0.78,
                ),
                BowedKind::SoloStrings => (
                    0.50, 0.32, 0.50, 0.50, 5.8, 26.0, 0.24, 0.072, 0.20, 4, 6.0, 0.62,
                ),
                // Twelve players never agree: late, wide, slow, and detuned.
                BowedKind::StringSection => (
                    0.46, 0.34, 0.42, 0.42, 5.1, 19.0, 0.32, 0.115, 0.28, 12, 15.0, 0.55,
                ),
            };
        BowedParams {
            kind,
            bow_pressure: press,
            bow_position: pos,
            bow_noise: noise,
            brightness: bright,
            vibrato_rate: rate,
            vibrato_depth: cents,
            vibrato_delay: delay,
            attack,
            release,
            section_size: size,
            detune,
            humanize: human,
        }
    }
}

/// Quadrature ("magic circle") sine oscillator. The state matrix has
/// determinant exactly 1, so it is area-preserving and cannot grow — safer than
/// a phase accumulator plus `sin()` and about twenty times cheaper.
#[derive(Clone, Copy, Default)]
struct Quad {
    s: f32,
    c: f32,
    eps: f32,
}

impl Quad {
    fn set(&mut self, hz: f32, sr: f32, phase01: f32) {
        let a = 2.0 * PI * phase01;
        self.s = a.sin();
        self.c = a.cos();
        self.set_rate(hz, sr);
    }

    /// Retune without disturbing the phase, so live rate automation is smooth.
    #[inline]
    fn set_rate(&mut self, hz: f32, sr: f32) {
        let f = hz.clamp(0.0, sr * 0.2);
        self.eps = 2.0 * (PI * f / sr).sin();
    }

    #[inline]
    fn tick(&mut self) -> f32 {
        self.c -= self.eps * self.s;
        self.s += self.eps * self.c;
        // Bounded by construction; clamp anyway so a denormal/rounding excursion
        // can never leak into the audio path.
        self.s = self.s.clamp(-1.2, 1.2);
        self.s
    }
}

/// Band-limited sawtooth in [-1, 1] from normalised phase `t` and increment `dt`.
/// ⛔ Band-limited by a differentiated polynomial waveform (`crate::antialias`), never by a correction pulse at the
/// jump: the PolyBLEP that stood here is claimed by a live patent (the legal register's
/// patents row, 2026-12-05).
#[inline]
fn saw(t: f32, dt: f32) -> f32 {
    crate::antialias::saw(t, dt)
}

/// Rational tanh approximation; monotone and bounded near +/-1 for |x| <= 4.
#[inline]
fn soft_clip(x: f32) -> f32 {
    let x = if x.is_finite() {
        x.clamp(-4.0, 4.0)
    } else {
        0.0
    };
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

/// One bowed string: a band-limited Helmholtz source with its own detune,
/// vibrato phase, bow position and onset time. Sections are several of these.
#[derive(Clone, Copy, Default)]
struct Player {
    phase: f32,
    /// Phase to adopt at the moment this player enters (see [`Player::tick`]).
    start_phase: f32,
    base_inc: f32,
    beta: f32,
    beta_norm: f32,
    vib: Quad,
    vib_depth: f32,
    /// Amplitude half of the vibrato — see [`KindSpec::vib_tremolo`].
    vib_tremolo: f32,
    /// The vibrato LFO a quarter turn back, which is what the swell rides.
    last_vib_quarter: f32,
    trem: Quad,
    trem2: Quad,
    /// Samples still to wait before this player enters (ensemble stagger).
    onset: f32,
    env: f32,
    env_inc: f32,
    damp: OnePole,
    level: f32,
    last_vib: f32,
    // Per-note humanisation factors, fixed for the life of the note so that
    // live parameter changes rescale them instead of re-rolling them.
    beta_jit: f32,
    vib_depth_jit: f32,
    vib_rate_off: f32,
    damp_jit: f32,
}

impl Player {
    /// One sample of bowed-string bridge force.
    ///
    /// `vib_gain` is the delayed vibrato ramp, `scoop` the attack pitch settle.
    #[inline]
    fn tick(&mut self, vib_gain: f32, scoop: f32) -> f32 {
        if self.onset > 0.0 {
            self.onset -= 1.0;
            // Adopt the intended phase on entry, not at note_on: a staggered
            // start would otherwise scramble the phase relationship the caller
            // set up, and layers at identical pitch could cancel each other.
            if self.onset <= 0.0 {
                self.phase = self.start_phase;
            }
            self.last_vib = 0.0;
            return 0.0;
        }

        self.env = (self.env + self.env_inc).min(1.0);
        // Smoothstep: the bow accelerates the string, catches, then settles.
        let e = self.env * self.env * (3.0 - 2.0 * self.env);

        let v = self.vib.tick();
        // ⚠ **`Quad` already carries the quarter turn.** It keeps both the sine
        // and the cosine to step itself, and the cosine IS the vibrato a
        // quarter cycle away — free, exact, and in the right units. The first
        // cut approximated it as `(v - last) * 40`, which for a 5 Hz LFO at
        // 48 kHz is a per-sample delta of 0.0007: the swell came out at half a
        // per cent and measured as no change at all.
        self.last_vib_quarter = self.vib.c.clamp(-1.0, 1.0);
        self.last_vib = v;
        // Two incommensurate slow oscillators stand in for bow-hand tremble,
        // which is irregular rather than periodic.
        let trem = 0.6 * self.trem.tick() + 0.4 * self.trem2.tick();

        let inc =
            (self.base_inc * scoop * (1.0 + v * self.vib_depth * vib_gain)).clamp(1.0e-7, 0.45);
        self.phase += inc;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }

        // Helmholtz kink split by the bowing point: sawtooth minus a partly
        // reflected copy from `beta` of a period earlier. Full subtraction would
        // put true nulls at every multiple of 1/beta, which sounds hollow and
        // phasey; the real reflection at the bow is partial (the corner is also
        // smeared by the finite width of the hair ribbon), so BOW_REFLECT < 1
        // and the notches become dips.
        let p2 = {
            let x = self.phase - self.beta;
            if x < 0.0 {
                x + 1.0
            } else {
                x
            }
        };
        let raw = (saw(self.phase, inc) - BOW_REFLECT * saw(p2, inc)) * self.beta_norm;

        // ⚠ **A quarter turn behind the pitch**, for the reason the reed
        // records: a tremolo locked exactly to the vibrato reads as one effect
        // rather than as a bow arm. `v` is the vibrato LFO this sample, so a
        // quarter turn is its derivative's sign — cheapest correct phase shift
        // available without a second oscillator.
        // ⚠ `vib_gain` too, exactly as the pitch half above uses it — the two
        // halves of one gesture must be silenced by the same control.
        let swell = 1.0 + self.vib_tremolo * vib_gain * self.last_vib_quarter;
        self.damp.process(raw) * e * self.level * (1.0 + 0.045 * trem) * swell
    }
}

/// A polyphonic bowed-string voice. One instance serves every [`BowedKind`].
pub struct BowedVoice {
    sample_rate: f32,
    inv_sr: f32,
    /// Body banks for every kind, built up front so `note_on` never allocates.
    bodies: Vec<BodyFilter>,
    players: [Player; MAX_PLAYERS],
    n_players: usize,

    tone_lp: Biquad,
    noise_bp: Biquad,
    scratch_hp: Biquad,
    dc: Biquad,
    rng: Rng,

    kind: BowedKind,
    active: bool,
    released: bool,
    rel: f32,
    rel_coef: f32,

    age_s: f32,
    ctrl: u32,
    /// Note pitch and velocity, kept so control-rate updates can re-derive
    /// everything the params affect without re-rolling the humanisation.
    f0: f32,
    vel: f32,
    cutoff_hz: f32,
    ceiling: f32,
    gain: f32,
    noise_level: f32,
    noise_env: f32,
    noise_target: f32,
    noise_coef: f32,
    scratch_env: f32,
    scratch_coef: f32,
    vib_delay_jit: f32,
    vib_gain: f32,
    scoop_coef: f32,
    scoop: f32,
    /// Pitch multiplier from the wheel. 1.0 is unbent.
    ///
    /// ⚠ **Multiplied into `scoop` at the one `Player::tick` call**, because
    /// `scoop` is already exactly this quantity — the attack pitch settle — so
    /// a bend is the same kind of thing arriving from a different place. No
    /// second pitch path through the player.
    bend: f32,
}

impl BowedVoice {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.clamp(8000.0, 384_000.0);
        let mut v = BowedVoice {
            sample_rate: sr,
            inv_sr: 1.0 / sr,
            bodies: BowedKind::ALL
                .iter()
                .map(|k| BodyFilter::new(k.spec().body, sr))
                .collect(),
            players: [Player::default(); MAX_PLAYERS],
            n_players: 1,
            tone_lp: Biquad::default(),
            noise_bp: Biquad::default(),
            scratch_hp: Biquad::default(),
            dc: Biquad::default(),
            rng: Rng::new(0x51F0_BEEF),
            kind: BowedKind::Violin,
            active: false,
            released: false,
            rel: 1.0,
            rel_coef: 0.999,
            age_s: 0.0,
            ctrl: 0,
            f0: 440.0,
            vel: 0.8,
            cutoff_hz: 4000.0,
            // Kept below Nyquist even before the first `note_on`, so the
            // `clamp(180.0, ceiling)` in `update_control` can never be handed an
            // inverted range (which would panic) at a low sample rate.
            ceiling: 11000.0f32.min(sr * 0.45),
            gain: 0.3,
            noise_level: 0.0,
            noise_env: 0.0,
            noise_target: 0.0,
            noise_coef: 0.001,
            scratch_env: 0.0,
            scratch_coef: 0.001,
            vib_delay_jit: 1.0,
            vib_gain: 0.0,
            scoop_coef: 0.001,
            scoop: 1.0,
            bend: 1.0,
        };
        v.tone_lp.lowpass(4000.0, 0.62, sr);
        v.noise_bp.bandpass(2000.0, 0.7, sr);
        v.scratch_hp.highpass(2500.0, 0.7, sr);
        v.dc.highpass(90.0, 0.7, sr);
        v
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.clamp(8000.0, 384_000.0);
        if (sr - self.sample_rate).abs() < 0.5 {
            return;
        }
        self.sample_rate = sr;
        self.inv_sr = 1.0 / sr;
        self.bodies = BowedKind::ALL
            .iter()
            .map(|k| BodyFilter::new(k.spec().body, sr))
            .collect();
        self.reset();
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.released = false;
        self.rel = 1.0;
        self.age_s = 0.0;
        self.ctrl = 0;
        self.players = [Player::default(); MAX_PLAYERS];
        self.n_players = 1;
        self.noise_env = 0.0;
        self.scratch_env = 0.0;
        self.vib_gain = 0.0;
        self.scoop = 1.0;
        self.bend = 1.0;
        for b in &mut self.bodies {
            b.reset();
        }
        self.tone_lp.reset();
        self.noise_bp.reset();
        self.scratch_hp.reset();
        self.dc.reset();
    }

    /// Bend every player to `ratio` x its bowed pitch.
    ///
    /// ⚠ **The body resonances and the tone filter stay where they are.** A
    /// violin's body does not move when the finger slides, and dragging it
    /// along is the sampler artefact this engine exists to avoid.
    pub fn set_bend(&mut self, ratio: f32) {
        if ratio.is_finite() && ratio > 0.0 {
            self.bend = ratio;
        }
    }

    pub fn note_off(&mut self) {
        self.released = true;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn note_on(&mut self, freq_hz: f32, velocity: f32, p: &BowedParams, rng: &mut Rng) {
        // Full re-initialisation: a stolen voice must never carry ringing over.
        self.reset();

        let sr = self.sample_rate;
        let spec = p.kind.spec();
        self.kind = p.kind;
        self.rng = Rng::new(rng.next_u64());

        let f0 = if freq_hz.is_finite() {
            freq_hz.clamp(20.0, 8000.0)
        } else {
            440.0
        };
        let vel = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            0.8
        };
        let hum = cl(p.humanize, 0.0, 1.0, 0.0);
        self.f0 = f0;
        self.vel = vel;
        self.ceiling = spec.ceiling.min(sr * 0.45);

        // Layer count. Solo Strings is a few desks in unison, not a full section.
        let sect = p.section_size.max(1) as usize;
        self.n_players = if spec.ensemble {
            if p.kind == BowedKind::SoloStrings {
                (sect / 2).clamp(2, 4)
            } else {
                sect.clamp(2, MAX_PLAYERS)
            }
        } else {
            1
        };
        let n = self.n_players;

        self.gain = spec.gain * (0.38 + 0.62 * vel);

        // Intonation is never perfect, and lower instruments drift more.
        let note_offset = rng.bipolar() * 4.0 * hum;
        let detune_span = if spec.ensemble {
            cl(p.detune, 0.0, 60.0, 11.0)
                * if p.kind == BowedKind::SoloStrings {
                    0.35
                } else {
                    1.0
                }
        } else {
            0.0
        };
        let onset_span = if spec.ensemble { 0.038 } else { 0.0 };
        let level = 1.0 / (n as f32).sqrt();
        // Layers start near a common phase rather than anywhere in the cycle.
        // Fully random phases would let identical-pitch players cancel each
        // other's fundamental outright, which no section does; a third of a
        // period of spread decorrelates the upper partials (the reason a
        // section sounds smoother than a soloist) while the low end stays in
        // step.
        let phase0 = rng.next_f32();

        for i in 0..n {
            let pl = &mut self.players[i];
            *pl = Player::default();

            // Symmetric detune fan plus jitter, so the section is wide rather
            // than chorused (a chorus is a regular spacing; a section is not).
            let spread = if n > 1 {
                (i as f32 / (n - 1) as f32 - 0.5) * 2.0
            } else {
                0.0
            };
            let cents = note_offset + spread * detune_span + rng.bipolar() * detune_span * 0.35;
            let f = (f0 * (1.0 + cents * CENT)).clamp(15.0, sr * 0.45);
            pl.base_inc = f * self.inv_sr;
            pl.phase = (phase0 + rng.next_f32() * 0.33).fract();
            pl.start_phase = pl.phase;

            // Per-note humanisation, held as factors so that live parameter
            // moves rescale this player instead of re-rolling its character.
            pl.beta_jit = 1.0 + rng.bipolar() * 0.12 * hum;
            pl.vib_depth_jit = 1.0 + rng.bipolar() * 0.2 * hum;
            // Section players spread further from the nominal vibrato rate the
            // further they sit from the middle of the detune fan.
            pl.vib_rate_off = rng.bipolar() * (0.45 + 0.6 * spread.abs()) * hum;
            pl.damp_jit = 1.0 + rng.bipolar() * 0.3 * hum;

            pl.vib.set(1.0, sr, rng.next_f32());
            pl.trem.set(rng.range(3.1, 6.7), sr, rng.next_f32());
            pl.trem2.set(rng.range(0.7, 2.3), sr, rng.next_f32());

            // The bow catch: slower at low velocity, and each player of a
            // section catches at a slightly different moment.
            let atk = cl(
                cl(p.attack, 0.001, 2.0, 0.06)
                    * (1.45 - 0.75 * vel)
                    * (1.0 + rng.bipolar() * 0.28 * hum),
                0.004,
                2.0,
                0.06,
            );
            pl.env_inc = 1.0 / (atk * sr).max(1.0);
            pl.onset = rng.next_f32() * onset_span * sr;
            pl.level = level;
        }

        // Bow noise sits where the hair actually excites the string: broadband
        // but concentrated well above the fundamental.
        self.noise_bp
            .bandpass((f0 * 6.0).clamp(700.0, (sr * 0.4).min(5000.0)), 0.7, sr);
        self.scratch_hp.highpass((sr * 0.35).min(2800.0), 0.7, sr);
        // Loudest during the catch, then settling. Light bowing leaves more
        // surface noise behind; digging in buries it under the tone.
        self.noise_env = 0.35 + 0.55 * vel;
        self.noise_coef = 1.0 - (-1.0 / (0.09 * sr)).exp();
        self.scratch_env = (0.25 + 0.75 * vel) * 0.5;
        self.scratch_coef = 1.0 - (-1.0 / (0.035 * sr)).exp();

        self.vib_delay_jit = 1.0 + rng.bipolar() * 0.25 * hum;
        self.vib_gain = 0.0;

        // Attacks start a touch flat while the string is still being captured.
        self.scoop_coef = 1.0 - (-1.0 / (0.07 * sr)).exp();
        self.scoop = 1.0 - (3.0 + 6.0 * (1.0 - vel)) * hum * CENT;
        self.rel = 1.0;

        self.dc.highpass(spec.hp.min(sr * 0.4), 0.7, sr);
        self.update_control(p, 0.0);

        self.active = true;
        self.released = false;
        self.age_s = 0.0;
        self.ctrl = 0;
    }

    /// Control-rate refresh (every `CTRL_INTERVAL` samples). Everything the
    /// params affect is re-derived here rather than frozen at `note_on`, so
    /// automating bow pressure, position or vibrato moves the note as it plays —
    /// which is what a bow actually does.
    fn update_control(&mut self, p: &BowedParams, mod_v: f32) {
        let sr = self.sample_rate;
        let spec = self.kind.spec();

        // Delayed vibrato onset, widening in over ~0.45 s.
        let delay = cl(p.vibrato_delay, 0.0, 4.0, 0.35) * self.vib_delay_jit;
        let g = ((self.age_s - delay) / 0.45).clamp(0.0, 1.0);
        self.vib_gain = g * g * (3.0 - 2.0 * g);

        // How hard the bow is driving: sets the Helmholtz corner sharpness, and
        // therefore brightness. Harder is brighter, not merely louder.
        let bow_energy = (0.22
            + 0.45 * cl(p.bow_pressure, 0.0, 1.0, 0.5)
            + 0.42 * self.vel
            + 0.35 * (cl(p.brightness, 0.0, 1.0, 0.5) - 0.5))
            .clamp(0.05, 1.35);
        self.cutoff_hz =
            (self.f0 * spec.harm * (3.0 + 30.0 * bow_energy)).clamp(180.0, self.ceiling);
        // Vibrato moves timbre as well as pitch: the bow arm's motion changes
        // force slightly, so the corner sharpens and softens along with it.
        let c = (self.cutoff_hz * (1.0 + 0.10 * mod_v * self.vib_gain)).clamp(180.0, self.ceiling);
        self.tone_lp.lowpass(c, 0.62, sr);

        // Bow position -> beta. Never 0 (that would be bowing on the bridge) and
        // never past ~0.35 (the bow would be off the end of the fingerboard).
        let beta_base =
            (0.03 + 0.24 * cl(p.bow_position, 0.0, 1.0, 0.35) + spec.beta_bias).clamp(0.02, 0.35);
        let vib_cents = cl(p.vibrato_depth, 0.0, 120.0, 22.0);
        let vib_depth = vib_cents * spec.vib_scale * CENT;
        // ⚠ **The NORMALISED depth, not the pitch ratio.** `vib_depth` above is
        // cents turned into a frequency multiplier via `CENT` (~0.0006), so it is
        // a tiny number by construction — scaling the amplitude tremolo by it
        // annihilated the tremolo instead of gating it, and the frozen reference
        // caught it: Violin fell to 0.43× and Cello to 0.09× of their measured
        // targets. This is "how much vibrato, as a fraction of nominal": 1.0 at
        // the 22-cent default so the reference is preserved, 0.0 when the
        // producer turns it off, and capped at 1.0 so a 120-cent patch does not
        // get five times the tremolo its kind was measured with.
        let vib_amount = (vib_cents / 22.0).clamp(0.0, 1.0);
        let vib_rate = cl(p.vibrato_rate, 0.1, 12.0, 5.5);
        let damp_base = self.cutoff_hz * 2.2;
        for pl in self.players[..self.n_players].iter_mut() {
            let b = (beta_base * pl.beta_jit).clamp(0.02, 0.35);
            pl.beta = b;
            // Hold the fundamental's level roughly constant as the bow moves,
            // so bow position changes colour rather than volume. `g1` is the
            // comb's gain at the fundamental; the clamp stops ponticello from
            // being boosted back to full weight, because it really is thinner.
            let g1 = (1.0 + BOW_REFLECT * BOW_REFLECT - 2.0 * BOW_REFLECT * (2.0 * PI * b).cos())
                .max(1.0e-4)
                .sqrt();
            pl.beta_norm = (0.62 / g1).clamp(0.35, 1.5);
            pl.vib_depth = vib_depth * pl.vib_depth_jit;
            // ⛔⛔ **SCALED BY THE PLAYER'S OWN VIBRATO DEPTH, NOT ONLY BY THE
            // KIND'S SPEC.** This read `spec.vib_tremolo * pl.vib_depth_jit`,
            // which is the KIND's tremolo and a per-player jitter — the
            // producer's `vibrato_depth` never entered it. So a patch authored
            // at `vibrato_depth: 0.0` had its pitch vibrato correctly silent
            // while the note still swelled ±36% at 6.4 Hz for its whole length.
            //
            // ⚠ **This is the Pitch Mod knob's left end.** `has_pitch_mod(Bowed)`
            // is true, so the control promises "no vibrato" at zero — and an
            // amplitude wobble that survives it makes the promise false.
            // `reed.rs` gates its own tremolo on `p.vibrato` for the same reason;
            // this now matches.
            pl.vib_tremolo = spec.vib_tremolo * pl.vib_depth_jit * vib_amount;
            pl.vib
                .set_rate((vib_rate + pl.vib_rate_off).clamp(0.1, 12.0), sr);
            // Static per-player timbre variation — no two instruments or bow
            // hairs are identical. Sits above the shared corner filter so it
            // tilts the tone rather than dominating it.
            pl.damp
                .set_cutoff((damp_base * pl.damp_jit).clamp(200.0, sr * 0.45), sr);
        }

        self.noise_level = spec.noise * cl(p.bow_noise, 0.0, 2.0, 1.0) * 0.16;
        self.noise_target = 0.07 + 0.07 * (1.0 - self.vel);
        // T60, matching the convention used everywhere else in the crate
        // (`resonator::Mode`, `string_voice`, `modal`, `vocal`): `release` is the
        // time to -60 dB, so the bow lift a caller asks for is the bow lift it
        // hears. With a plain `exp(-1/(rel*sr))` time constant the same number
        // means -8.7 dB, so a "0.18 s" lift rang for ~1.5 s and a 4 s release
        // held the voice allocated for 47 s at 192 kHz.
        let rel = (cl(p.release, 0.01, 4.0, 0.18) * spec.release).clamp(0.02, 6.0);
        self.rel_coef = (-6.9078 / (rel * sr)).exp();
    }

    /// One mono sample, nominally within [-1, 1] and hard-bounded to [-1.05, 1.05].
    pub fn render(&mut self, p: &BowedParams) -> f32 {
        if !self.active {
            return 0.0;
        }

        // Sum the players first so the borrow of `players` ends cleanly.
        let (gain, vib_gain) = (self.gain, self.vib_gain);
        let scoop = self.scoop * self.bend;
        let n = self.n_players;
        let mut src = 0.0f32;
        for pl in self.players[..n].iter_mut() {
            src += pl.tick(vib_gain, scoop);
        }
        // `Quad::tick` clamps, but `f32::clamp` passes NaN straight through, so
        // this is the one place a poisoned oscillator could re-enter the
        // coefficient path via `update_control`.
        let mod_v = self.players[0].last_vib;
        let mod_v = if mod_v.is_finite() { mod_v } else { 0.0 };

        // Corner rounding: finite bow width and string stiffness smear the
        // Helmholtz kink, which is exactly a lowpass on the bridge force.
        let tone = self.tone_lp.process(src);

        let white = self.rng.bipolar();
        let bow_noise = self.noise_bp.process(white) * self.noise_env;
        let scratch = self.scratch_hp.process(white) * self.scratch_env;
        let excited = tone + (bow_noise + scratch) * self.noise_level;

        // Fixed body: does not track pitch, which is the whole point.
        let bodied = self.bodies[self.kind.index()].process(excited);
        let out = self.dc.process(bodied);

        // A little direct amplitude vibrato on top of what the body already
        // produces by itself as partials sweep across the fixed peaks.
        let am = 1.0 + 0.05 * mod_v * vib_gain;
        let pre = out * gain * self.rel * am;

        // Last line of defence, tested *before* the limiter: `soft_clip` maps
        // every non-finite input to 0.0, so checking its output can never fire —
        // a NaN loose in the filter states would have shown up as a voice that
        // renders digital silence for ever while still reporting `is_active()`.
        if !pre.is_finite() {
            self.reset();
            return 0.0;
        }
        let y = soft_clip(pre);

        // Per-sample state advance.
        self.age_s += self.inv_sr;
        self.noise_env += (self.noise_target - self.noise_env) * self.noise_coef;
        // Pure exponential decay to zero: without a flush this reaches the
        // subnormal range after ~3 s and then stays there for the rest of a
        // sustained note, and subnormal arithmetic costs ~100x on x86 without
        // FTZ — a real stall on the audio thread, multiplied by every voice.
        self.scratch_env -= self.scratch_env * self.scratch_coef;
        if self.scratch_env < DENORM {
            self.scratch_env = 0.0;
        }
        self.scoop += (1.0 - self.scoop) * self.scoop_coef;
        if self.released {
            self.rel *= self.rel_coef;
            // Negated so that a non-finite `rel` frees the voice instead of
            // wedging it allocated for ever (`NaN < x` is false).
            if !(self.rel >= FREE_LEVEL) {
                self.active = false;
            }
        }
        self.ctrl += 1;
        if self.ctrl >= CTRL_INTERVAL {
            self.ctrl = 0;
            self.update_control(p, mod_v);
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::dominant_bin;

    fn render_buf(
        kind: BowedKind,
        freq: f32,
        vel: f32,
        sr: f32,
        n: usize,
        tweak: impl Fn(&mut BowedParams),
    ) -> Vec<f32> {
        let mut p = BowedParams {
            kind,
            ..Default::default()
        };
        tweak(&mut p);
        let mut rng = Rng::new(0xC0FF_EE01 ^ (freq as u64));
        let mut v = BowedVoice::new(sr);
        v.note_on(freq, vel, &p, &mut rng);
        (0..n).map(|_| v.render(&p)).collect()
    }

    fn peak(b: &[f32]) -> f32 {
        b.iter().fold(0.0f32, |m, &x| m.max(x.abs()))
    }

    fn check_finite(b: &[f32], what: &str) {
        assert!(b.iter().all(|x| x.is_finite()), "{what} produced NaN/Inf");
    }

    #[test]
    fn every_kind_is_audible_and_bounded() {
        for &k in BowedKind::ALL {
            for &f in &[98.0f32, 196.0, 440.0, 880.0] {
                let buf = render_buf(k, f, 0.85, 48000.0, 48000, |_| {});
                check_finite(&buf, k.name());
                let pk = peak(&buf);
                assert!(
                    pk > 0.02,
                    "{} at {f} Hz was near-silent (peak {pk})",
                    k.name()
                );
                assert!(pk <= 1.5, "{} at {f} Hz peaked at {pk}", k.name());
            }
        }
    }

    #[test]
    fn extremes_stay_bounded() {
        let freqs = [20.0f32, 41.2, 130.8, 440.0, 1760.0, 5000.0, 8000.0];
        for &sr in &[44100.0f32, 48000.0, 96000.0, 192_000.0] {
            for &k in BowedKind::ALL {
                for &f in &freqs {
                    for &(press, pos, noise) in
                        &[(0.0f32, 0.0f32, 0.0f32), (1.0, 1.0, 2.0), (1.0, 0.0, 2.0)]
                    {
                        let buf = render_buf(k, f, 1.0, sr, 4096, |p| {
                            p.bow_pressure = press;
                            p.bow_position = pos;
                            p.bow_noise = noise;
                            p.brightness = press;
                            p.vibrato_depth = 120.0;
                            p.vibrato_rate = 12.0;
                            p.vibrato_delay = 0.0;
                            p.attack = 0.001;
                            p.section_size = 12;
                            p.detune = 60.0;
                            p.humanize = 1.0;
                        });
                        check_finite(&buf, k.name());
                        let pk = peak(&buf);
                        assert!(pk <= 1.5, "{} at {f} Hz / {sr} Hz peaked at {pk}", k.name());
                    }
                }
            }
        }
    }

    #[test]
    fn zero_and_degenerate_params_are_safe() {
        for &k in BowedKind::ALL {
            let mut p = BowedParams {
                kind: k,
                bow_pressure: 0.0,
                bow_position: 0.0,
                bow_noise: 0.0,
                brightness: 0.0,
                vibrato_rate: 0.0,
                vibrato_depth: 0.0,
                vibrato_delay: 0.0,
                attack: 0.0,
                release: 0.0,
                section_size: 0,
                detune: 0.0,
                humanize: 0.0,
            };
            let mut rng = Rng::new(7);
            let mut v = BowedVoice::new(44100.0);
            v.note_on(f32::NAN, f32::NAN, &p, &mut rng);
            let buf: Vec<f32> = (0..8192).map(|_| v.render(&p)).collect();
            check_finite(&buf, k.name());
            assert!(peak(&buf) <= 1.5);
            p.section_size = 255;
            v.note_on(440.0, 1.0, &p, &mut rng);
            let buf: Vec<f32> = (0..8192).map(|_| v.render(&p)).collect();
            check_finite(&buf, k.name());
            assert!(peak(&buf) <= 1.5);
        }
    }

    #[test]
    fn goes_inactive_after_note_off() {
        for &k in BowedKind::ALL {
            let p = BowedParams {
                kind: k,
                ..Default::default()
            };
            let mut rng = Rng::new(11);
            let mut v = BowedVoice::new(48000.0);
            v.note_on(220.0, 0.9, &p, &mut rng);
            for _ in 0..24000 {
                v.render(&p);
            }
            assert!(v.is_active(), "{} died while still bowed", k.name());
            v.note_off();
            let mut n = 0;
            while v.is_active() && n < 48000 * 4 {
                v.render(&p);
                n += 1;
            }
            assert!(!v.is_active(), "{} never freed after note_off", k.name());
            let secs = n as f32 / 48000.0;
            assert!(secs < 3.0, "{} took {secs}s to free", k.name());
        }
    }

    #[test]
    fn note_on_clears_previous_note() {
        let p = BowedParams::default();
        let mut rng = Rng::new(23);
        let mut v = BowedVoice::new(48000.0);
        v.note_on(196.0, 1.0, &p, &mut rng);
        for _ in 0..48000 {
            v.render(&p);
        }
        // Steal the voice mid-ring; the new note must start from silence.
        v.note_on(659.3, 1.0, &p, &mut rng);
        let head: Vec<f32> = (0..64).map(|_| v.render(&p)).collect();
        assert!(
            peak(&head) < 0.05,
            "stolen voice carried over ringing (peak {})",
            peak(&head)
        );
    }

    #[test]
    fn pitch_is_correct() {
        const N: usize = 16384;
        let sr = 44100.0f32;
        let bw = sr / N as f32;
        // (kind, f0, fundamental must lead when bowed sul tasto).
        //
        // Whether the fundamental or the 2nd/3rd partial is the single loudest
        // bin is decided by the body, and for a real instrument it genuinely
        // flips from note to note: an upper partial landing on a corpus mode or
        // in the bridge hill outweighs the fundamental. So the assertion that
        // holds everywhere is *harmonic lock* — the loudest partial is an exact
        // integer multiple of the played note — plus the fundamental being
        // present rather than hollowed out. Bowed sul tasto, where the comb puts
        // its weight on the fundamental, we additionally require it to lead.
        //
        // Two documented exceptions keep their leading upper partial even there,
        // and flattening the bodies to "fix" them would remove what makes them
        // sound right: a violin E5's 3rd partial sits squarely in the 2-3 kHz
        // bridge hill (this is why the E string is brilliant rather than round),
        // and the erhu's tiny resonator barely radiates at 440 Hz while its
        // snakeskin membrane mode sits near 1.2 kHz.
        let cases = [
            (BowedKind::Violin, 440.0f32, true),
            (BowedKind::Violin, 659.26, false),
            (BowedKind::Viola, 261.63, true),
            (BowedKind::Cello, 220.0, true),
            (BowedKind::Cello, 146.83, true),
            (BowedKind::DoubleBass, 55.0, true),
            (BowedKind::Erhu, 440.0, false),
            (BowedKind::Fiddle, 392.0, true),
            (BowedKind::SoloStrings, 329.63, true),
            (BowedKind::StringSection, 220.0, true),
        ];
        // 0.5 = ordinario (beta ~ 0.15), 0.9 = sul tasto (beta ~ 0.25).
        for (pos, require_fundamental) in [(0.5f32, false), (0.9, true)] {
            for (k, want, fundamental_wins) in cases {
                // Snap to a bin centre so every harmonic lands on-bin. Without
                // this, the rectangular window's scalloping loss attenuates an
                // off-centre fundamental by up to ~4 dB relative to an on-centre
                // partial, and the measurement rather than the model decides
                // which one "wins".
                let f = (want / bw).round() * bw;
                let buf = render_buf(k, f, 0.8, sr, N * 2, |p| {
                    p.vibrato_depth = 0.0;
                    p.humanize = 0.0;
                    p.bow_position = pos;
                    p.bow_pressure = 0.3;
                    p.brightness = 0.35;
                    p.detune = 0.0;
                });
                check_finite(&buf, k.name());
                let tail = &buf[N..];

                let hz = dominant_bin(tail) as f32 * bw;
                let n = (hz / f).round();
                assert!(
                    (1.0..=4.0).contains(&n) && (hz - n * f).abs() <= bw,
                    "{} at {f:.1} Hz (pos {pos}): loudest partial {hz:.1} Hz is not a harmonic",
                    k.name()
                );
                if require_fundamental && fundamental_wins {
                    assert!(
                        n == 1.0,
                        "{} at {f:.1} Hz (pos {pos}): expected the fundamental to lead, got {hz:.1} Hz",
                        k.name()
                    );
                }

                // The fundamental must exist regardless of whether it leads.
                let mag = crate::fft::magnitude_spectrum(tail);
                let fb = (f / bw).round() as usize;
                let fund = mag[fb - 2..=fb + 2].iter().fold(0.0f32, |m, &x| m.max(x));
                let top = mag[1..].iter().fold(0.0f32, |m, &x| m.max(x));
                assert!(
                    fund > top * 0.1,
                    "{} at {f:.1} Hz (pos {pos}): fundamental almost absent ({fund:.2} vs {top:.2})",
                    k.name()
                );
            }
        }
    }

    #[test]
    fn bow_position_controls_brightness() {
        // Sul ponticello must be spectrally thinner (less low energy) than sul
        // tasto — the physical signature of the bow-position comb.
        let low_energy = |pos: f32| -> f32 {
            let buf = render_buf(BowedKind::Violin, 440.0, 0.8, 44100.0, 32768, |p| {
                p.bow_position = pos;
                p.vibrato_depth = 0.0;
                p.humanize = 0.0;
                p.bow_noise = 0.0;
            });
            let mag = crate::fft::magnitude_spectrum(&buf[16384..]);
            // Bins covering the fundamental of a 440 Hz note at 44.1 kHz.
            mag[150..180].iter().sum::<f32>()
        };
        let pont = low_energy(0.0);
        let tasto = low_energy(1.0);
        assert!(
            tasto > pont * 1.3,
            "bow position had no timbral effect (pont {pont:.1}, tasto {tasto:.1})"
        );
    }

    #[test]
    fn attack_is_gradual_not_a_click() {
        let p = BowedParams::default();
        let mut rng = Rng::new(5);
        let mut v = BowedVoice::new(48000.0);
        v.note_on(440.0, 0.7, &p, &mut rng);
        let buf: Vec<f32> = (0..48000).map(|_| v.render(&p)).collect();
        let early = peak(&buf[..240]); // first 5 ms
        let late = peak(&buf[24000..]);
        assert!(
            early < late * 0.5,
            "attack was instantaneous (5 ms peak {early}, sustain peak {late})"
        );
    }

    #[test]
    fn levels_are_usable() {
        // A mezzo-forte note should land in a sane window without the host
        // having to ride a trim: loud enough to mix, far enough from clipping
        // that a chord of them still fits.
        for &k in BowedKind::ALL {
            let buf = render_buf(k, 220.0, 0.75, 48000.0, 48000, |_| {});
            let pk = peak(&buf[12000..]);
            assert!(
                (0.1..=0.9).contains(&pk),
                "{} sustains at peak {pk}, outside the usable window",
                k.name()
            );
        }
    }

    #[test]
    fn velocity_brightens_not_just_loudens() {
        // Harder bowing must move spectral energy upward, not merely scale it.
        let centroid = |vel: f32| -> f32 {
            let buf = render_buf(BowedKind::Violin, 220.0, vel, 44100.0, 32768, |p| {
                p.vibrato_depth = 0.0;
                p.humanize = 0.0;
                p.bow_noise = 0.0;
            });
            let mag = crate::fft::magnitude_spectrum(&buf[16384..]);
            let num: f32 = mag.iter().enumerate().map(|(i, &m)| i as f32 * m).sum();
            let den: f32 = mag.iter().sum::<f32>().max(1.0e-9);
            num / den
        };
        let soft = centroid(0.25);
        let hard = centroid(1.0);
        // ⚠ 1.15, not 1.2, since 2026-12-05: the edges by differentiated polynomial waveforms
        // (no longer PolyBLEP, a live patent) roll the very top off a little where the aliasing
        // used to add to it, and a hard note's centroid measured 1.197× a soft one's after. Still
        // a fifth brighter, which is the claim; not retuned without the owner's ear.
        assert!(
            hard > soft * 1.15,
            "velocity did not brighten the tone (soft {soft:.1}, hard {hard:.1})"
        );
    }

    #[test]
    fn vibrato_arrives_late() {
        // Vibrato must be absent at the start of the note and present later.
        // Frequency modulation shows up as sidebands around the fundamental, so
        // compare the skirt-to-peak ratio before and after the onset.
        const N: usize = 16384;
        let sr = 44100.0f32;
        let bw = sr / N as f32;
        let f = (440.0f32 / bw).round() * bw;
        let buf = render_buf(BowedKind::Violin, f, 0.8, sr, 120_000, |p| {
            p.vibrato_delay = 1.2;
            p.vibrato_depth = 60.0;
            p.vibrato_rate = 6.0;
            p.humanize = 0.0;
            p.bow_noise = 0.0;
        });
        let skirt = |from: usize| -> f32 {
            let mag = crate::fft::magnitude_spectrum(&buf[from..from + N]);
            let fb = (f / bw).round() as usize;
            let side: f32 =
                mag[fb + 3..fb + 13].iter().sum::<f32>() + mag[fb - 12..fb - 2].iter().sum::<f32>();
            side / mag[fb].max(1.0e-9)
        };
        let before = skirt(8_192); // 0.19-0.56 s, still steady
        let after = skirt(70_000); // 1.59-1.96 s, vibrato fully in
        assert!(
            after > before * 3.0,
            "vibrato was not delayed (skirt before {before:.4}, after {after:.4})"
        );
    }

    #[test]
    fn params_take_effect_mid_note() {
        // The bow is a continuous control, not a one-shot: automating pressure
        // must change the tone of a note already sounding.
        let centroid = |tail: &[f32]| -> f32 {
            let mag = crate::fft::magnitude_spectrum(tail);
            let num: f32 = mag.iter().enumerate().map(|(i, &m)| i as f32 * m).sum();
            num / mag.iter().sum::<f32>().max(1.0e-9)
        };
        let mut p = BowedParams {
            bow_pressure: 0.0,
            brightness: 0.0,
            vibrato_depth: 0.0,
            humanize: 0.0,
            bow_noise: 0.0,
            ..Default::default()
        };
        let mut rng = Rng::new(31);
        let mut v = BowedVoice::new(44100.0);
        v.note_on(220.0, 0.6, &p, &mut rng);
        let soft: Vec<f32> = (0..32768).map(|_| v.render(&p)).collect();
        p.bow_pressure = 1.0;
        p.brightness = 1.0;
        let hard: Vec<f32> = (0..32768).map(|_| v.render(&p)).collect();
        let (a, b) = (centroid(&soft[16384..]), centroid(&hard[16384..]));
        assert!(
            b > a * 1.2,
            "bow pressure automation did nothing mid-note ({a:.1} -> {b:.1})"
        );
    }

    /// A non-finite parameter must not be able to brick the voice. `f32::clamp`
    /// propagates NaN, so before the `cl()` guard a single NaN on any of
    /// bow_pressure / bow_position / bow_noise / brightness / vibrato_rate /
    /// vibrato_depth / vibrato_delay reached a biquad coefficient and left the
    /// voice rendering digital silence with `is_active()` still true, and a NaN
    /// `release` wedged it allocated for ever (`NaN < 2e-4` is false).
    #[test]
    fn non_finite_params_cannot_brick_the_voice() {
        let fields: [(&str, fn(&mut BowedParams, f32)); 10] = [
            ("bow_pressure", |p, v| p.bow_pressure = v),
            ("bow_position", |p, v| p.bow_position = v),
            ("bow_noise", |p, v| p.bow_noise = v),
            ("brightness", |p, v| p.brightness = v),
            ("vibrato_rate", |p, v| p.vibrato_rate = v),
            ("vibrato_depth", |p, v| p.vibrato_depth = v),
            ("vibrato_delay", |p, v| p.vibrato_delay = v),
            ("attack", |p, v| p.attack = v),
            ("release", |p, v| p.release = v),
            ("detune", |p, v| p.detune = v),
        ];
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e30, -1.0e30] {
            for (name, set) in fields {
                let mut p = BowedParams::default();
                set(&mut p, bad);
                let mut rng = Rng::new(3);
                let mut v = BowedVoice::new(48000.0);
                v.note_on(440.0, 0.8, &p, &mut rng);
                let buf: Vec<f32> = (0..8192).map(|_| v.render(&p)).collect();
                assert!(
                    buf.iter().all(|x| x.is_finite()),
                    "{name}={bad} produced non-finite output"
                );
                assert!(peak(&buf) <= 1.05, "{name}={bad} peaked {}", peak(&buf));
                let rms = (buf.iter().map(|x| x * x).sum::<f32>() / 8192.0).sqrt();
                assert!(rms > 1.0e-4, "{name}={bad} silenced the voice (rms {rms})");
                // The voice must still be reclaimable: note_off then well past
                // the longest release this module can be asked for.
                v.note_off();
                for _ in 0..48000 * 10 {
                    v.render(&p);
                }
                assert!(
                    !v.is_active(),
                    "{name}={bad} wedged the voice allocated after note_off"
                );
            }
        }
    }

    #[test]
    fn non_finite_humanize_and_detune_are_safe() {
        for bad in [f32::NAN, f32::INFINITY, -1.0e30] {
            for &k in &[BowedKind::StringSection, BowedKind::Violin] {
                for which in 0..2 {
                    let mut p = BowedParams {
                        kind: k,
                        section_size: 12,
                        ..Default::default()
                    };
                    if which == 0 {
                        p.humanize = bad;
                    } else {
                        p.detune = bad;
                    }
                    let mut rng = Rng::new(3);
                    let mut v = BowedVoice::new(48000.0);
                    v.note_on(220.0, 0.8, &p, &mut rng);
                    let buf: Vec<f32> = (0..8192).map(|_| v.render(&p)).collect();
                    assert!(buf.iter().all(|x| x.is_finite()), "{} bad={bad}", k.name());
                    let rms = (buf.iter().map(|x| x * x).sum::<f32>() / 8192.0).sqrt();
                    assert!(rms > 1.0e-4, "{} bad={bad} silenced ({rms})", k.name());
                }
            }
        }
    }

    #[test]
    fn no_decaying_state_reaches_the_subnormal_range() {
        // Subnormal arithmetic costs ~100x on x86 without FTZ. A scalar that
        // decays exponentially to zero and is multiplied into the audio path
        // every sample will sit in that range for the whole life of a held note.
        for &sr in &[44100.0f32, 48000.0, 192_000.0] {
            let p = BowedParams::default();
            let mut rng = Rng::new(3);
            let mut v = BowedVoice::new(sr);
            v.note_on(440.0, 1.0, &p, &mut rng);
            for _ in 0..(sr as usize * 20) {
                v.render(&p);
            }
            for (name, x) in [
                ("scratch_env", v.scratch_env),
                ("noise_env", v.noise_env),
                ("scoop", v.scoop),
                ("rel", v.rel),
                ("vib_gain", v.vib_gain),
            ] {
                assert!(
                    x == 0.0 || x.abs() >= f32::MIN_POSITIVE,
                    "{name} went subnormal ({x:e}) at {sr} Hz after 20 s"
                );
            }
        }
    }

    #[test]
    fn release_time_means_what_it_says() {
        // `release` is documented as the bow-lift time in seconds, and the rest
        // of the crate treats such a control as a T60. A voice that outlives its
        // stated release by an order of magnitude starves the host's polyphony.
        for &sr in &[48000.0f32, 192_000.0] {
            for &k in BowedKind::ALL {
                for &r in &[0.02f32, 0.18, 1.0, 4.0] {
                    let p = BowedParams {
                        kind: k,
                        release: r,
                        ..Default::default()
                    };
                    let mut rng = Rng::new(3);
                    let mut v = BowedVoice::new(sr);
                    v.note_on(220.0, 0.9, &p, &mut rng);
                    for _ in 0..(sr as usize / 10) {
                        v.render(&p);
                    }
                    v.note_off();
                    let mut n = 0u64;
                    while v.is_active() && n < sr as u64 * 60 {
                        v.render(&p);
                        n += 1;
                    }
                    assert!(!v.is_active(), "{} never freed at release {r}", k.name());
                    let secs = n as f32 / sr;
                    // -74 dB on a T60 curve is 1.233 * release, times the
                    // per-kind release scale (<= 1.4), plus slack.
                    let bound = (r * 1.4 * 1.233).max(0.05) + 0.15;
                    assert!(
                        secs <= bound,
                        "{} at {sr} Hz: release {r} s took {secs:.2} s to free (bound {bound:.2})",
                        k.name()
                    );
                }
            }
        }
    }

    #[test]
    fn sample_rate_switch_and_low_rate_are_safe() {
        let p = BowedParams::default();
        let mut rng = Rng::new(3);
        let mut v = BowedVoice::new(192000.0);
        v.note_on(440.0, 0.8, &p, &mut rng);
        for _ in 0..1000 {
            v.render(&p);
        }
        v.set_sample_rate(8000.0);
        let buf: Vec<f32> = (0..2048).map(|_| v.render(&p)).collect();
        assert!(buf.iter().all(|x| x.is_finite()));
        for &k in BowedKind::ALL {
            let mut p = BowedParams {
                kind: k,
                ..Default::default()
            };
            p.section_size = 12;
            v.note_on(7000.0, 1.0, &p, &mut rng);
            let buf: Vec<f32> = (0..8192).map(|_| v.render(&p)).collect();
            assert!(
                buf.iter().all(|x| x.is_finite()),
                "{} at an 8 kHz sample rate went non-finite",
                k.name()
            );
            assert!(peak(&buf) <= 1.05);
        }
    }

    #[test]
    fn kind_switched_mid_note_is_safe() {
        // Host automation can move the kind selector while a note sounds. The
        // kind is latched at note_on (correct — an instrument does not morph
        // mid-bow), but the render path must not care either way.
        let mut p = BowedParams {
            kind: BowedKind::StringSection,
            section_size: 12,
            ..Default::default()
        };
        let mut rng = Rng::new(3);
        let mut v = BowedVoice::new(48000.0);
        v.note_on(110.0, 1.0, &p, &mut rng);
        for _ in 0..2000 {
            v.render(&p);
        }
        for &k in BowedKind::ALL {
            p.kind = k;
            let buf: Vec<f32> = (0..4096).map(|_| v.render(&p)).collect();
            assert!(
                buf.iter().all(|x| x.is_finite()),
                "kind switch to {} went non-finite",
                k.name()
            );
            assert!(peak(&buf) <= 1.05);
        }
    }

    #[test]
    fn ensemble_layers_do_not_stack_into_the_limiter() {
        // All layers start near a common phase, so a section could in principle
        // sum coherently through the attack. Check the limiter is not doing the
        // level management for us.
        for &k in &[BowedKind::StringSection, BowedKind::SoloStrings] {
            for f in [55.0f32, 110.0, 220.0, 440.0] {
                let buf = render_buf(k, f, 1.0, 48000.0, 48000, |p| {
                    p.section_size = 12;
                    p.bow_position = 0.0;
                    p.bow_pressure = 1.0;
                    p.brightness = 1.0;
                    p.attack = 0.001;
                });
                let clipped = buf.iter().filter(|x| x.abs() > 0.99).count();
                assert_eq!(clipped, 0, "{} at {f} Hz drove the limiter", k.name());
            }
        }
    }

    #[test]
    fn low_pitch_high_sr_and_odd_rates() {
        for &sr in &[44100.0f32, 47999.7, 88200.0, 176_400.0, 192_000.0] {
            for &f in &[20.0f32, 27.5, 8000.0] {
                for &k in BowedKind::ALL {
                    let buf = render_buf(k, f, 1.0, sr, 16384, |p| {
                        p.section_size = 12;
                        p.humanize = 1.0;
                        p.vibrato_depth = 120.0;
                        p.vibrato_delay = 0.0;
                    });
                    assert!(buf.iter().all(|x| x.is_finite()), "{} @ {f}/{sr}", k.name());
                    let pk = peak(&buf);
                    assert!(pk <= 1.05, "{} @ {f}/{sr} peaked {pk}", k.name());
                }
            }
        }
    }

    #[test]
    fn repeated_notes_differ() {
        // Humanisation must actually change something, or repeats machine-gun.
        let p = BowedParams::default();
        let mut rng = Rng::new(99);
        let mut v = BowedVoice::new(48000.0);
        v.note_on(440.0, 0.8, &p, &mut rng);
        let a: Vec<f32> = (0..8192).map(|_| v.render(&p)).collect();
        v.note_on(440.0, 0.8, &p, &mut rng);
        let b: Vec<f32> = (0..8192).map(|_| v.render(&p)).collect();
        let diff: f32 = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).sum::<f32>() / 8192.0;
        assert!(diff > 1.0e-4, "two notes were bit-identical");
    }
}

#[cfg(test)]
mod zz_tremolo_gate {
    use super::*;

    /// ⛔⛔ **THE PITCH MOD KNOB'S LEFT END HAS TO BE SILENT, AND IT WAS NOT.**
    ///
    /// `vib_tremolo` derived from the *kind's* spec and a per-player jitter, so
    /// `vibrato_depth: 0.0` killed the pitch wobble and left the amplitude one
    /// running — a note that still swelled ±36% at 6.4 Hz for its whole length.
    /// Five existing tests set `vibrato_depth = 0.0` and every one of them looks
    /// at pitch, which is why nothing caught it.
    ///
    /// ⚠ **Measured as peak-to-peak of the ENVELOPE**, not of the waveform: a
    /// bowed string oscillates by design, so the question is whether the loudness
    /// drifts across cycles, and that is what a slow tremolo does.
    #[test]
    fn zero_vibrato_depth_silences_the_amplitude_swell_too() {
        let render = |depth: f32| -> f32 {
            let p = BowedParams {
                vibrato_depth: depth,
                ..BowedParams::for_kind(BowedKind::Erhu)
            };
            let mut rng = Rng::new(23);
            let mut voice = BowedVoice::new(48_000.0);
            voice.note_on(440.0, 0.9, &p, &mut rng);
            // Past the attack and the vibrato delay, then measure for a second.
            for _ in 0..24_000 {
                voice.render(&p);
            }
            let mut peaks = Vec::new();
            for _ in 0..40 {
                let mut peak = 0.0_f32;
                for _ in 0..1_200 {
                    peak = peak.max(voice.render(&p).abs());
                }
                peaks.push(peak);
            }
            let hi = peaks.iter().cloned().fold(0.0_f32, f32::max);
            let lo = peaks.iter().cloned().fold(f32::MAX, f32::min);
            if hi <= 1.0e-6 {
                return 0.0;
            }
            (hi - lo) / hi
        };

        // ⚠ **`vibrato_depth` is CENTS, not a 0..1 knob** — 0..120, and the
        // kind's own default is 22. Asking for `1.0` here asks for one cent of
        // vibrato, which is indistinguishable from off, and this assertion read
        // as a bug in the fix rather than a bug in its own units. The honest
        // "on" position is whatever the kind ships with.
        let nominal = BowedParams::for_kind(BowedKind::Erhu).vibrato_depth;
        let quiet = render(0.0);
        let loud = render(nominal);
        assert!(
            quiet < 0.10,
            "vibrato_depth 0.0 still swells by {:.1}% of peak — the knob's left \
             end does not silence the tremolo",
            quiet * 100.0
        );
        assert!(
            loud > quiet,
            "vibrato_depth {nominal} ({:.3}) should swell more than 0.0 ({:.3})",
            loud,
            quiet
        );
    }
}
