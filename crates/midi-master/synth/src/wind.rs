//! Wind instruments â€” flutes, reeds and brass â€” built as a *sourceâ€“filter*
//! model instead of "wavetable through a low-pass".
//!
//! Three things make the difference between a convincing wind and a synth pad,
//! and all three are missing from an oscillator-plus-filter approach:
//!
//! 1. **The source spectrum is a real reed/jet spectrum.** Partials are summed
//!    explicitly so each family's defining acoustic fact can be stated directly:
//!    a clarinet's cylindrical bore, closed at the reed, only supports odd
//!    resonances, so its even partials are suppressed by roughly 18 dB *below
//!    the tone-hole lattice cutoff* (~1500 Hz for a Bb clarinet, Benade) and
//!    return above it. Conical instruments (oboe, bassoon, sax) support the full
//!    series. Brass spectra are shallow and extend enormously with dynamics.
//!
//! 2. **Fixed formants.** Every kind runs through a `BodyFilter` whose peaks do
//!    NOT track the played pitch â€” bell and bore radiation resonances measured
//!    on real instruments (Meyer, *Acoustics and the Performance of Music*;
//!    the standard text on the physics of musical instruments).
//!
//! 3. **Breath that is breath, not static.** The previous version added flat
//!    white noise at a constant level, which the ear reads as tape hiss sitting
//!    behind the note. Real jet/reed turbulence is band-limited, centred on a
//!    multiple of the playing frequency (so it *moves with the pitch*), gated by
//!    the acoustic flow (so it pulses at the note frequency rather than sitting
//!    still), and overwhelmingly an *onset* phenomenon â€” a loud chiff for a few
//!    tens of milliseconds and then only a few percent of the tone. All four
//!    properties are implemented here, and the default breath amount is
//!    deliberately conservative.
//!
//! Partials are generated from one phase accumulator via the Chebyshev
//! recurrence `sin(nÏ†) = 2cos(Ï†)Â·sin((nâˆ’1)Ï†) âˆ’ sin((nâˆ’2)Ï†)`, recomputed from a
//! fresh `sin_cos` every sample. That costs one transcendental per sample for
//! any number of partials, keeps every partial phase-locked through vibrato and
//! pitch scoops, and cannot drift or blow up because nothing is integrated.
//! There is no feedback loop anywhere in the voice, so stability is structural
//! rather than tuned.

use crate::resonator::{Biquad, BodyFilter, BodyPeak, OnePole};
use crate::rng::Rng;
use core::f32::consts::TAU;

/// Upper bound on summed partials. 32 covers a bassoon's audible series at its
/// lowest notes; above that the partials are below the noise floor anyway.
const MAX_PARTIALS: usize = 32;

/// Spectrum/gain recalculation interval in samples. Pitch and vibrato are still
/// per-sample; only the (slow) spectral envelope is block-rate.
const CONTROL_INTERVAL: u32 = 32;

/// RMS the normalised partial sum is driven to, before body filter and envelope.
/// Leaves ~12 dB of headroom for formant boost and crest factor.
const TARGET_RMS: f32 = 0.13;

/// Which instrument the voice is currently modelling.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WindKind {
    Flute,
    Piccolo,
    PanFlute,
    Recorder,
    Ocarina,
    Shakuhachi,
    Whistle,
    Clarinet,
    Oboe,
    Bassoon,
    EnglishHorn,
    Saxophone,
    Trumpet,
    Trombone,
    FrenchHorn,
    Tuba,
}

impl WindKind {
    /// Every variant, in declaration order (index matches `self as usize`).
    pub const ALL: &'static [WindKind] = &[
        WindKind::Flute,
        WindKind::Piccolo,
        WindKind::PanFlute,
        WindKind::Recorder,
        WindKind::Ocarina,
        WindKind::Shakuhachi,
        WindKind::Whistle,
        WindKind::Clarinet,
        WindKind::Oboe,
        WindKind::Bassoon,
        WindKind::EnglishHorn,
        WindKind::Saxophone,
        WindKind::Trumpet,
        WindKind::Trombone,
        WindKind::FrenchHorn,
        WindKind::Tuba,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            WindKind::Flute => "Flute",
            WindKind::Piccolo => "Piccolo",
            WindKind::PanFlute => "Pan Flute",
            WindKind::Recorder => "Recorder",
            WindKind::Ocarina => "Ocarina",
            WindKind::Shakuhachi => "Shakuhachi",
            WindKind::Whistle => "Whistle",
            WindKind::Clarinet => "Clarinet",
            WindKind::Oboe => "Oboe",
            WindKind::Bassoon => "Bassoon",
            WindKind::EnglishHorn => "English Horn",
            WindKind::Saxophone => "Saxophone",
            WindKind::Trumpet => "Trumpet",
            WindKind::Trombone => "Trombone",
            WindKind::FrenchHorn => "French Horn",
            WindKind::Tuba => "Tuba",
        }
    }
}

/// Player/patch-level controls. Everything that is *instrument* rather than
/// *performance* lives in the per-kind table below, not here.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WindParams {
    pub kind: WindKind,
    /// Breath-noise amount, 0..1. Default is intentionally low: at 0.28 the
    /// sustained noise measures 3-8% of the tone's RMS on most kinds, which
    /// reads as air rather than hiss. Kinds whose `breath_scale` is deliberately
    /// large land higher on purpose (pan flute ~12%, shakuhachi ~18% - muraiki
    /// is the point of the instrument). The onset chiff is several times louder
    /// than the sustained level in every case.
    pub breath: f32,
    /// Playing dynamic, 0..1. Raises the excitation cutoff, so louder is
    /// genuinely brighter â€” the effect is dramatic on brass and mild on flutes.
    pub brightness: f32,
    /// Vibrato frequency in Hz. Human vibrato lives at 5â€“6 Hz.
    pub vibrato_rate: f32,
    /// Scales each kind's natural vibrato depth, 0..1.
    pub vibrato_depth: f32,
    /// Seconds before vibrato begins, then a ~0.5 s fade-in. Players do not
    /// start a note with vibrato already running.
    pub vibrato_delay: f32,
    /// Nominal attack in seconds; each kind scales this (a horn is slower than
    /// a piccolo). Default 0.045 s.
    pub attack: f32,
    /// Nominal release in seconds, likewise scaled per kind.
    pub release: f32,
    /// Slow random wander of breath pressure, 0..1. Keeps sustained notes from
    /// sounding frozen and stops repeated notes sounding identical.
    pub tremor: f32,
}

impl Default for WindParams {
    fn default() -> Self {
        WindParams {
            kind: WindKind::Flute,
            breath: 0.28,
            brightness: 0.5,
            vibrato_rate: 5.4,
            vibrato_depth: 0.6,
            vibrato_delay: 0.35,
            attack: 0.045,
            release: 0.12,
            tremor: 0.5,
        }
    }
}

impl WindParams {
    /// Sensible starting points for each instrument, as a **player** would set
    /// them up rather than as the body resonates.
    ///
    /// ⛔⛔ **THIS DID NOT EXIST, AND SIXTEEN INSTRUMENTS SHARED ONE PLAYER.**
    /// `KindSpec` below already gives every kind its own bore, formants and
    /// rolloff, so a flute and a tuba differ in *timbre*. Everything about how
    /// they are **blown** — breath noise, vibrato rate, vibrato width, how long
    /// a player waits before starting vibrato, how fast the note speaks — came
    /// from one `Default::default()`, which is a flute. So our tuba vibrated
    /// like a flute, our recorder vibrated like a flute, and every held note in
    /// the family moved at exactly the same rate by exactly the same amount.
    ///
    /// Mike, 2026-09-01: *"the Flute's don't sound like they are humanly played
    /// like they should"*. Measured across a held note, ours modulated **1.6% to
    /// 5.7%** where the recorded references modulate **7.8% to 14.3%** — and all
    /// of ours modulated by nearly the same amount as each other, which is the
    /// part that gives it away as one instrument wearing different bodies.
    ///
    /// ⚠ **The figures are the instruments own, not copied from a reference.**
    /// A recorder is played almost without vibrato and a shakuhachi is played
    /// with muraiki — deliberate breath noise is the point of it. Those are
    /// facts about the instruments, and they are what makes sixteen of them
    /// sound like sixteen.
    pub fn for_kind(kind: WindKind) -> Self {
        let (breath, brightness, rate, depth, delay, attack, release, tremor) = match kind {
            // Flutes: an air jet across an edge, so audible breath and a wide,
            // slow vibrato the player leans into.
            WindKind::Flute => (0.22, 0.50, 5.0, 0.55, 0.30, 0.050, 0.12, 0.45),
            WindKind::Piccolo => (0.19, 0.64, 5.9, 0.42, 0.24, 0.032, 0.09, 0.38),
            // Breathy by construction: an open pipe with no fipple.
            WindKind::PanFlute => (0.36, 0.44, 4.6, 0.52, 0.34, 0.055, 0.14, 0.58),
            // A fipple does the work, so the player adds very little.
            WindKind::Recorder => (0.16, 0.46, 4.8, 0.26, 0.42, 0.038, 0.10, 0.28),
            WindKind::Ocarina => (0.14, 0.40, 5.0, 0.34, 0.36, 0.044, 0.11, 0.32),
            // Muraiki — over-blown breath noise is the instrument, not a defect.
            WindKind::Shakuhachi => (0.44, 0.48, 4.2, 0.72, 0.20, 0.070, 0.16, 0.72),
            WindKind::Whistle => (0.10, 0.58, 5.6, 0.38, 0.30, 0.028, 0.08, 0.24),
            // Reeds. Classical clarinet is played nearly straight; oboe and
            // bassoon carry a narrower, faster vibrato than a flute.
            WindKind::Clarinet => (0.12, 0.44, 5.2, 0.20, 0.45, 0.048, 0.12, 0.34),
            WindKind::Oboe => (0.14, 0.56, 5.5, 0.50, 0.28, 0.042, 0.11, 0.40),
            WindKind::Bassoon => (0.16, 0.38, 4.9, 0.44, 0.32, 0.062, 0.15, 0.40),
            WindKind::EnglishHorn => (0.15, 0.46, 5.2, 0.48, 0.30, 0.052, 0.13, 0.40),
            WindKind::Saxophone => (0.21, 0.54, 5.7, 0.60, 0.20, 0.040, 0.12, 0.52),
            // Brass. A lip reed is quiet at the onset and the big horns speak
            // slowly — a tuba is nearly three times a piccolo.
            WindKind::Trumpet => (0.10, 0.64, 6.0, 0.44, 0.26, 0.034, 0.10, 0.34),
            WindKind::Trombone => (0.11, 0.50, 5.2, 0.34, 0.32, 0.058, 0.14, 0.34),
            WindKind::FrenchHorn => (0.12, 0.42, 4.8, 0.30, 0.36, 0.078, 0.18, 0.34),
            WindKind::Tuba => (0.13, 0.34, 4.6, 0.26, 0.38, 0.092, 0.20, 0.34),
        };
        WindParams {
            kind,
            breath,
            brightness,
            vibrato_rate: rate,
            vibrato_depth: depth,
            vibrato_delay: delay,
            attack,
            release,
            tremor,
        }
    }
}

// ---------------------------------------------------------------------------
// Per-kind acoustic description
// ---------------------------------------------------------------------------

/// Everything that distinguishes one instrument from another. All frequencies
/// are in Hz and all times in seconds.
struct KindSpec {
    /// Partials attempted before the Nyquist mask is applied.
    n_partials: usize,
    /// Additional `1/n^tilt` on top of the baseline `1/n` source rolloff.
    /// Small = bright and buzzy (brass, oboe); large = near-sinusoidal (ocarina).
    tilt: f32,
    /// Excitation low-pass corner at the softest and loudest dynamics. The ratio
    /// between them *is* the brightness-vs-loudness law; brass ratios are huge.
    fc_soft: f32,
    fc_loud: f32,
    /// Corner steepness in 6 dB/oct units.
    fc_order: u8,
    /// Gain applied to even partials below `even_cutoff`. 1.0 for everything
    /// except the clarinet's cylindrical bore.
    even_low: f32,
    even_cutoff: f32,
    /// Fixed radiation/bore formants â€” these never track the played pitch.
    body: &'static [BodyPeak],
    /// Overall breath-noise scaling for this instrument.
    breath_scale: f32,
    /// Noise band-pass centre as a multiple of the played frequency.
    breath_track: f32,
    /// Fixed secondary noise band ("air" around the embouchure).
    breath_air: f32,
    /// Onset chiff level as a multiple of the sustained breath level.
    chiff: f32,
    /// Time constant of the onset transient.
    chiff_time: f32,
    /// Amplitude accent riding on the onset transient (brass "pop").
    overshoot: f32,
    /// Attack/release scaling relative to the nominal param values.
    attack_rel: f32,
    release_rel: f32,
    /// Natural vibrato: fractional pitch deviation and amplitude depth.
    vib_pitch: f32,
    vib_amp: f32,
    /// Attack pitch scoop in cents (negative-going) and its time constant.
    /// Brass players arrive at pitch from below as the lip frequency settles.
    scoop_cents: f32,
    scoop_time: f32,
    /// Output trim, calibrated so all kinds peak in the same region.
    level: f32,
}

// Body/formant data. Sources: Meyer, *Acoustics and the Performance of Music*
// (formant regions per instrument) and Benade's tone-hole-lattice / bell cutoff
// frequencies quoted in the standard text on the physics of musical instruments.
static BODY_FLUTE: [BodyPeak; 2] = [
    // Flute's weak ~800 Hz air-column formant plus the breathy top octave.
    BodyPeak {
        freq: 800.0,
        q: 1.1,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 3200.0,
        q: 0.8,
        gain_db: 2.0,
    },
];
static BODY_PICCOLO: [BodyPeak; 2] = [
    BodyPeak {
        freq: 1400.0,
        q: 1.0,
        gain_db: 3.5,
    },
    BodyPeak {
        freq: 4200.0,
        q: 0.8,
        gain_db: 2.5,
    },
];
static BODY_PANFLUTE: [BodyPeak; 2] = [
    BodyPeak {
        freq: 750.0,
        q: 1.2,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 2200.0,
        q: 1.0,
        gain_db: 2.0,
    },
];
static BODY_RECORDER: [BodyPeak; 2] = [
    BodyPeak {
        freq: 900.0,
        q: 1.1,
        gain_db: 3.5,
    },
    BodyPeak {
        freq: 2600.0,
        q: 0.9,
        gain_db: 2.0,
    },
];
static BODY_OCARINA: [BodyPeak; 1] = [
    // A vessel flute is a Helmholtz resonator: one broad peak, almost no series.
    BodyPeak {
        freq: 1000.0,
        q: 0.9,
        gain_db: 4.0,
    },
];
static BODY_SHAKUHACHI: [BodyPeak; 2] = [
    BodyPeak {
        freq: 700.0,
        q: 1.1,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 1900.0,
        q: 1.0,
        gain_db: 3.0,
    },
];
static BODY_WHISTLE: [BodyPeak; 1] = [BodyPeak {
    freq: 2000.0,
    q: 0.8,
    gain_db: 2.5,
}];
static BODY_CLARINET: [BodyPeak; 2] = [
    // Meyer places clarinet formants near 1500â€“1700 Hz and 3700â€“4200 Hz.
    BodyPeak {
        freq: 1550.0,
        q: 1.0,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 3800.0,
        q: 1.1,
        gain_db: 2.5,
    },
];
static BODY_OBOE: [BodyPeak; 3] = [
    // Oboe: 1100 Hz and 2700 Hz principal formants, third region near 4500 Hz.
    BodyPeak {
        freq: 1100.0,
        q: 1.4,
        gain_db: 7.0,
    },
    BodyPeak {
        freq: 2700.0,
        q: 1.5,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 4500.0,
        q: 1.4,
        gain_db: 3.0,
    },
];
static BODY_BASSOON: [BodyPeak; 3] = [
    // Bassoon's main formant sits at 440â€“500 Hz regardless of the note played,
    // which is why the instrument sounds "the same colour" across its range.
    BodyPeak {
        freq: 470.0,
        q: 1.3,
        gain_db: 7.0,
    },
    BodyPeak {
        freq: 1150.0,
        q: 1.4,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 2050.0,
        q: 1.4,
        gain_db: 2.0,
    },
];
static BODY_ENGLISH_HORN: [BodyPeak; 3] = [
    BodyPeak {
        freq: 950.0,
        q: 1.4,
        gain_db: 7.0,
    },
    BodyPeak {
        freq: 2300.0,
        q: 1.4,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 3500.0,
        q: 1.3,
        gain_db: 2.0,
    },
];
static BODY_SAX: [BodyPeak; 3] = [
    BodyPeak {
        freq: 700.0,
        q: 1.2,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 1500.0,
        q: 1.3,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 2800.0,
        q: 1.3,
        gain_db: 2.0,
    },
];
static BODY_TRUMPET: [BodyPeak; 2] = [
    // Benade's bell cutoff for a trumpet is ~1200 Hz: below it energy reflects,
    // above it radiates, producing the characteristic formant at the cutoff.
    BodyPeak {
        freq: 1200.0,
        q: 1.2,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 2300.0,
        q: 1.3,
        gain_db: 3.0,
    },
];
static BODY_TROMBONE: [BodyPeak; 2] = [
    // Trombone bell cutoff ~700â€“800 Hz.
    BodyPeak {
        freq: 700.0,
        q: 1.2,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 1450.0,
        q: 1.2,
        gain_db: 3.0,
    },
];
static BODY_TUBA: [BodyPeak; 2] = [
    // The tuba has the lowest bell cutoff of the brass family, around 200 Hz.
    // Almost nothing above it radiates, which is why the instrument reads as
    // enormous and round rather than bright, even at full volume.
    BodyPeak {
        freq: 200.0,
        q: 1.0,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 520.0,
        q: 1.1,
        gain_db: 3.0,
    },
];
static BODY_HORN: [BodyPeak; 2] = [
    // French horn cutoff is the lowest of the brass, ~450 Hz â€” hence its dark,
    // covered sound even when played loudly.
    BodyPeak {
        freq: 480.0,
        q: 1.1,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 1100.0,
        q: 1.2,
        gain_db: 3.0,
    },
];

fn spec_for(kind: WindKind) -> &'static KindSpec {
    // Air-jet family: near-pure tone, fast rolloff, pronounced chiff.
    static FLUTE: KindSpec = KindSpec {
        n_partials: 14,
        tilt: 1.0,
        fc_soft: 1300.0,
        fc_loud: 3600.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_FLUTE,
        breath_scale: 1.0,
        breath_track: 2.3,
        breath_air: 3000.0,
        chiff: 6.0,
        chiff_time: 0.055,
        overshoot: 0.0,
        attack_rel: 1.2,
        release_rel: 0.9,
        vib_pitch: 0.006,
        vib_amp: 0.14,
        scoop_cents: 0.0,
        scoop_time: 0.02,
        level: 1.07,
    };
    static PICCOLO: KindSpec = KindSpec {
        n_partials: 8,
        tilt: 0.9,
        fc_soft: 2600.0,
        fc_loud: 7000.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_PICCOLO,
        breath_scale: 0.8,
        breath_track: 2.0,
        breath_air: 5000.0,
        chiff: 5.0,
        chiff_time: 0.04,
        overshoot: 0.0,
        attack_rel: 0.8,
        release_rel: 0.7,
        vib_pitch: 0.005,
        vib_amp: 0.12,
        scoop_cents: 0.0,
        scoop_time: 0.02,
        level: 1.30,
    };
    static PANFLUTE: KindSpec = KindSpec {
        n_partials: 10,
        tilt: 1.5,
        fc_soft: 900.0,
        fc_loud: 2200.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_PANFLUTE,
        breath_scale: 1.9,
        breath_track: 2.6,
        breath_air: 3500.0,
        chiff: 9.0,
        chiff_time: 0.07,
        overshoot: 0.0,
        attack_rel: 1.1,
        release_rel: 0.8,
        vib_pitch: 0.005,
        vib_amp: 0.16,
        scoop_cents: 0.0,
        scoop_time: 0.02,
        level: 0.95,
    };
    static RECORDER: KindSpec = KindSpec {
        n_partials: 10,
        tilt: 1.1,
        fc_soft: 1400.0,
        fc_loud: 2800.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_RECORDER,
        breath_scale: 1.1,
        breath_track: 2.2,
        breath_air: 3200.0,
        chiff: 7.0,
        chiff_time: 0.045,
        overshoot: 0.0,
        attack_rel: 0.8,
        release_rel: 0.7,
        // Baroque recorder technique uses little or no vibrato.
        vib_pitch: 0.0015,
        vib_amp: 0.05,
        scoop_cents: 0.0,
        scoop_time: 0.02,
        level: 1.17,
    };
    static OCARINA: KindSpec = KindSpec {
        n_partials: 3,
        tilt: 2.2,
        fc_soft: 900.0,
        fc_loud: 1800.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_OCARINA,
        breath_scale: 0.9,
        breath_track: 2.0,
        breath_air: 2600.0,
        chiff: 5.0,
        chiff_time: 0.05,
        overshoot: 0.0,
        attack_rel: 1.0,
        release_rel: 0.9,
        vib_pitch: 0.004,
        vib_amp: 0.12,
        scoop_cents: 0.0,
        scoop_time: 0.02,
        level: 1.18,
    };
    static SHAKUHACHI: KindSpec = KindSpec {
        n_partials: 12,
        tilt: 1.3,
        fc_soft: 1000.0,
        fc_loud: 3200.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_SHAKUHACHI,
        // The breathiest of the flutes by a wide margin (muraiki technique).
        breath_scale: 2.6,
        breath_track: 2.4,
        breath_air: 2600.0,
        chiff: 8.0,
        chiff_time: 0.09,
        overshoot: 0.0,
        attack_rel: 1.5,
        release_rel: 1.1,
        vib_pitch: 0.010,
        vib_amp: 0.25,
        scoop_cents: 25.0,
        scoop_time: 0.05,
        level: 0.94,
    };
    static WHISTLE: KindSpec = KindSpec {
        n_partials: 2,
        tilt: 3.0,
        fc_soft: 2000.0,
        fc_loud: 4000.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_WHISTLE,
        breath_scale: 0.4,
        breath_track: 1.8,
        breath_air: 4000.0,
        chiff: 4.0,
        chiff_time: 0.03,
        overshoot: 0.0,
        attack_rel: 0.7,
        release_rel: 0.7,
        vib_pitch: 0.008,
        vib_amp: 0.18,
        scoop_cents: 40.0,
        scoop_time: 0.04,
        level: 1.42,
    };
    // Cylindrical bore, closed at the reed: odd resonances only below the
    // tone-hole lattice cutoff. This single fact is the clarinet's timbre.
    static CLARINET: KindSpec = KindSpec {
        n_partials: 20,
        tilt: 0.6,
        fc_soft: 1400.0,
        fc_loud: 3500.0,
        fc_order: 2,
        even_low: 0.12,
        even_cutoff: 1500.0,
        body: &BODY_CLARINET,
        breath_scale: 0.5,
        breath_track: 3.0,
        breath_air: 2500.0,
        chiff: 3.0,
        chiff_time: 0.03,
        overshoot: 0.0,
        attack_rel: 1.0,
        release_rel: 0.8,
        // Orchestral clarinet playing is essentially vibrato-free.
        vib_pitch: 0.001,
        vib_amp: 0.04,
        scoop_cents: 0.0,
        scoop_time: 0.02,
        level: 1.25,
    };
    // Conical double reeds: full harmonic series, strong upper partials, and
    // deep fixed formants â€” the source of the "nasal" quality.
    static OBOE: KindSpec = KindSpec {
        n_partials: 24,
        tilt: 0.35,
        fc_soft: 1600.0,
        fc_loud: 4200.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_OBOE,
        breath_scale: 0.5,
        breath_track: 3.2,
        breath_air: 2800.0,
        chiff: 3.0,
        chiff_time: 0.03,
        overshoot: 0.0,
        attack_rel: 0.9,
        release_rel: 0.7,
        vib_pitch: 0.008,
        vib_amp: 0.20,
        scoop_cents: 0.0,
        scoop_time: 0.02,
        level: 0.98,
    };
    static BASSOON: KindSpec = KindSpec {
        n_partials: 26,
        tilt: 0.5,
        fc_soft: 1100.0,
        fc_loud: 3000.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_BASSOON,
        breath_scale: 0.55,
        breath_track: 3.5,
        breath_air: 2200.0,
        chiff: 3.5,
        chiff_time: 0.04,
        overshoot: 0.0,
        attack_rel: 1.2,
        release_rel: 0.9,
        vib_pitch: 0.006,
        vib_amp: 0.16,
        scoop_cents: 0.0,
        scoop_time: 0.02,
        level: 0.69,
    };
    static ENGLISH_HORN: KindSpec = KindSpec {
        n_partials: 24,
        tilt: 0.45,
        fc_soft: 1300.0,
        fc_loud: 3600.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_ENGLISH_HORN,
        breath_scale: 0.5,
        breath_track: 3.0,
        breath_air: 2600.0,
        chiff: 3.0,
        chiff_time: 0.035,
        overshoot: 0.0,
        attack_rel: 1.0,
        release_rel: 0.8,
        vib_pitch: 0.007,
        vib_amp: 0.18,
        scoop_cents: 0.0,
        scoop_time: 0.02,
        level: 0.97,
    };
    // Conical single reed: full series like the oboe but wider bore, so the
    // upper partials are less pronounced and the breath component is larger.
    static SAXOPHONE: KindSpec = KindSpec {
        n_partials: 22,
        tilt: 0.55,
        fc_soft: 1200.0,
        fc_loud: 3400.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_SAX,
        breath_scale: 1.2,
        breath_track: 2.6,
        breath_air: 2800.0,
        chiff: 4.0,
        chiff_time: 0.04,
        overshoot: 0.05,
        attack_rel: 0.9,
        release_rel: 0.9,
        vib_pitch: 0.007,
        vib_amp: 0.15,
        scoop_cents: 20.0,
        scoop_time: 0.03,
        level: 0.80,
    };
    // Brass: shallow source tilt plus an enormous softâ†’loud cutoff ratio. At pp
    // a trumpet is nearly a sine; at ff its spectrum reaches past 8 kHz. That
    // ratio, not the output gain, is what "brassy" means.
    static TRUMPET: KindSpec = KindSpec {
        n_partials: 26,
        tilt: 0.25,
        fc_soft: 800.0,
        fc_loud: 6500.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_TRUMPET,
        breath_scale: 0.35,
        breath_track: 3.5,
        breath_air: 3500.0,
        chiff: 3.0,
        chiff_time: 0.06,
        overshoot: 0.10,
        attack_rel: 1.0,
        release_rel: 0.8,
        vib_pitch: 0.004,
        vib_amp: 0.10,
        scoop_cents: 45.0,
        scoop_time: 0.035,
        level: 0.99,
    };
    static TROMBONE: KindSpec = KindSpec {
        n_partials: 28,
        tilt: 0.30,
        fc_soft: 650.0,
        fc_loud: 5200.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_TROMBONE,
        breath_scale: 0.35,
        breath_track: 3.5,
        breath_air: 3000.0,
        chiff: 3.0,
        chiff_time: 0.07,
        overshoot: 0.09,
        attack_rel: 1.3,
        release_rel: 0.9,
        vib_pitch: 0.003,
        vib_amp: 0.08,
        scoop_cents: 55.0,
        scoop_time: 0.045,
        level: 0.75,
    };
    static FRENCH_HORN: KindSpec = KindSpec {
        // Dark at rest but genuinely brassy when pushed â€” the "cuivrÃ©" effect.
        n_partials: 28,
        tilt: 0.35,
        fc_soft: 400.0,
        fc_loud: 4500.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_HORN,
        breath_scale: 0.45,
        breath_track: 3.0,
        breath_air: 2400.0,
        chiff: 2.5,
        chiff_time: 0.09,
        overshoot: 0.06,
        // The horn's soft, late-blooming attack is part of its identity.
        attack_rel: 1.8,
        release_rel: 1.1,
        vib_pitch: 0.002,
        vib_amp: 0.06,
        scoop_cents: 60.0,
        scoop_time: 0.06,
        level: 0.79,
    };

    static TUBA: KindSpec = KindSpec {
        // A very large conical bore playing an octave or more below the
        // trombone. The brass brightness-vs-dynamics law still applies, but
        // from a far darker starting point: even fortissimo the spectrum stays
        // well below a trumpet. Slow to speak, with a pronounced pitch scoop
        // while the long tubing settles.
        n_partials: 32,
        tilt: 0.45,
        fc_soft: 220.0,
        fc_loud: 2600.0,
        fc_order: 2,
        even_low: 1.0,
        even_cutoff: 1.0,
        body: &BODY_TUBA,
        breath_scale: 0.5,
        breath_track: 2.2,
        breath_air: 1600.0,
        chiff: 2.2,
        chiff_time: 0.11,
        overshoot: 0.05,
        attack_rel: 2.1,
        release_rel: 1.2,
        vib_pitch: 0.0015,
        vib_amp: 0.05,
        scoop_cents: 80.0,
        scoop_time: 0.075,
        level: 0.82,
    };

    match kind {
        WindKind::Flute => &FLUTE,
        WindKind::Piccolo => &PICCOLO,
        WindKind::PanFlute => &PANFLUTE,
        WindKind::Recorder => &RECORDER,
        WindKind::Ocarina => &OCARINA,
        WindKind::Shakuhachi => &SHAKUHACHI,
        WindKind::Whistle => &WHISTLE,
        WindKind::Clarinet => &CLARINET,
        WindKind::Oboe => &OBOE,
        WindKind::Bassoon => &BASSOON,
        WindKind::EnglishHorn => &ENGLISH_HORN,
        WindKind::Saxophone => &SAXOPHONE,
        WindKind::Trumpet => &TRUMPET,
        WindKind::Trombone => &TROMBONE,
        WindKind::FrenchHorn => &FRENCH_HORN,
        WindKind::Tuba => &TUBA,
    }
}

/// Is this kind driven by a vibrating reed or lip rather than an air jet?
/// Reeds get most of their dynamic range from spectral change, jets from level.
fn is_reed_or_brass(kind: WindKind) -> bool {
    matches!(
        kind,
        WindKind::Clarinet
            | WindKind::Oboe
            | WindKind::Bassoon
            | WindKind::EnglishHorn
            | WindKind::Saxophone
            | WindKind::Trumpet
            | WindKind::Trombone
            | WindKind::FrenchHorn
            | WindKind::Tuba
    )
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Stage {
    Idle,
    Attack,
    Sustain,
    Release,
}

/// Cubic soft saturation. Unity gain for small signals, exactly monotonic on
/// [-1.5, 1.5] and hard-bounded to [-1, 1] â€” the voice's last line of defence.
#[inline]
fn soft_clip(x: f32) -> f32 {
    let x = x.clamp(-1.5, 1.5);
    x - x * x * x * (1.0 / 6.75)
}

/// One monophonic wind voice.
pub struct WindVoice {
    sample_rate: f32,
    spec: &'static KindSpec,
    /// One prepared formant bank per kind, so `note_on` never allocates.
    bodies: Vec<BodyFilter>,
    body_index: usize,

    // Partial tables. `base_amp` is fixed for the note; `a_sin`/`a_cos` are the
    // block-rate result of applying the dynamic-dependent excitation low-pass.
    base_amp: [f32; MAX_PARTIALS],
    ph_cos: [f32; MAX_PARTIALS],
    ph_sin: [f32; MAX_PARTIALS],
    part_hz: [f32; MAX_PARTIALS],
    a_sin: [f32; MAX_PARTIALS],
    a_cos: [f32; MAX_PARTIALS],
    /// Pitch multiplier from the wheel. 1.0 is unbent.
    ///
    /// ⚠ **Into `fmul`**, which is already the instantaneous pitch multiplier
    /// vibrato, pressure tremor and the attack scoop all ride on — a bend is
    /// the same kind of thing from a different source.
    ///
    /// ⚠ **The bore's formants and the breath band do not follow it.** Those
    /// are the body of the instrument, and a flute player's embouchure bend
    /// does not resize the tube.
    bend: f32,
    n_active: usize,

    phase: f32,
    f0: f32,
    fc_ratio: f32,

    env: f32,
    stage: Stage,
    atk_coeff: f32,
    rel_coeff: f32,

    onset: f32,
    onset_coeff: f32,
    scoop: f32,
    scoop_coeff: f32,
    scoop_depth: f32,

    lfo_s: f32,
    lfo_c: f32,
    lfo_k: f32,
    vib_delay_left: u32,
    vib_ramp: f32,
    vib_ramp_inc: f32,
    vib_pitch: f32,
    vib_amp: f32,

    noise_rng: Rng,
    hp: Biquad,
    bp_tone: Biquad,
    bp_air: Biquad,
    breath_sustain: f32,
    breath_chiff: f32,
    breath_jitter: f32,

    tremor_a: OnePole,
    tremor_b: OnePole,
    tremor_gain: f32,
    tremor_pitch: f32,
    tremor_amp: f32,

    out_gain: f32,
    /// Velocity's contribution to the playing dynamic, fixed for the note.
    /// `brightness` is *not* folded in here: it is a live control and is read
    /// afresh by `update_spectrum` every block.
    vel_dyn: f32,
    dyn_floor: f32,
    ctl_counter: u32,
}

impl WindVoice {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.clamp(8000.0, 384000.0);
        let mut v = WindVoice {
            sample_rate: sr,
            spec: spec_for(WindKind::Flute),
            bodies: Vec::new(),
            body_index: 0,
            base_amp: [0.0; MAX_PARTIALS],
            ph_cos: [1.0; MAX_PARTIALS],
            ph_sin: [0.0; MAX_PARTIALS],
            part_hz: [0.0; MAX_PARTIALS],
            a_sin: [0.0; MAX_PARTIALS],
            a_cos: [0.0; MAX_PARTIALS],
            bend: 1.0,
            n_active: 0,
            phase: 0.0,
            f0: 440.0,
            fc_ratio: 1.0,
            env: 0.0,
            stage: Stage::Idle,
            atk_coeff: 0.01,
            rel_coeff: 0.999,
            onset: 0.0,
            onset_coeff: 0.999,
            scoop: 0.0,
            scoop_coeff: 0.999,
            scoop_depth: 0.0,
            lfo_s: 0.0,
            lfo_c: 1.0,
            lfo_k: 0.0,
            vib_delay_left: 0,
            vib_ramp: 0.0,
            vib_ramp_inc: 0.0,
            vib_pitch: 0.0,
            vib_amp: 0.0,
            noise_rng: Rng::new(1),
            hp: Biquad::default(),
            bp_tone: Biquad::default(),
            bp_air: Biquad::default(),
            breath_sustain: 0.0,
            breath_chiff: 0.0,
            breath_jitter: 1.0,
            tremor_a: OnePole::default(),
            tremor_b: OnePole::default(),
            tremor_gain: 0.0,
            tremor_pitch: 0.0,
            tremor_amp: 0.0,
            out_gain: 0.0,
            vel_dyn: 0.5,
            dyn_floor: 0.7,
            ctl_counter: 0,
        };
        v.build_bodies();
        v
    }

    /// Rebuild the per-kind formant banks. The only allocating operation in the
    /// voice, and it runs from `new`/`set_sample_rate` only.
    fn build_bodies(&mut self) {
        self.bodies.clear();
        self.bodies.reserve(WindKind::ALL.len());
        for &k in WindKind::ALL {
            self.bodies
                .push(BodyFilter::new(spec_for(k).body, self.sample_rate));
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr.clamp(8000.0, 384000.0);
        self.build_bodies();
        self.reset();
    }

    /// Bend the blown pitch to `ratio` x the note.
    pub fn set_bend(&mut self, ratio: f32) {
        if ratio.is_finite() && ratio > 0.0 {
            self.bend = ratio;
        }
    }

    pub fn note_on(&mut self, freq_hz: f32, velocity: f32, p: &WindParams, rng: &mut Rng) {
        self.reset();

        let sr = self.sample_rate;
        let spec = spec_for(p.kind);
        self.spec = spec;
        self.body_index = p.kind as usize;
        self.noise_rng = Rng::new(rng.next_u64());

        let vel = velocity.clamp(0.0, 1.0);
        // A few cents of intonation error per note; players are not oscillators.
        let detune = 1.0 + rng.range(-0.0022, 0.0022);
        self.f0 = (freq_hz * detune).clamp(8.0, sr * 0.45);
        self.phase = rng.range(0.0, TAU);

        // ---- fixed part of the source spectrum -----------------------------
        let nyq = sr * 0.46;
        self.n_active = 0;
        for i in 0..spec.n_partials.min(MAX_PARTIALS) {
            let n = (i + 1) as f32;
            let f = n * self.f0;
            if f >= nyq {
                break;
            }
            // Baseline 1/n of a reed/jet pulse, plus the per-family extra tilt.
            let mut a = n.powf(-(1.0 + spec.tilt));
            if (i + 1) % 2 == 0 && spec.even_low < 1.0 {
                // Cylindrical-bore even-partial suppression, released above the
                // tone-hole lattice cutoff where the bore no longer behaves as a
                // stopped pipe.
                let t = ((f - spec.even_cutoff) / spec.even_cutoff).clamp(0.0, 1.0);
                a *= spec.even_low + (1.0 - spec.even_low) * t * t * (3.0 - 2.0 * t);
            }
            // Per-note partial jitter: no two notes are spectrally identical.
            a *= 1.0 + rng.range(-0.07, 0.07);
            // Scattered partial phases keep the crest factor low, as in a real
            // radiated spectrum where each partial has its own propagation delay.
            let theta = rng.range(0.0, TAU);
            self.base_amp[i] = a;
            self.ph_cos[i] = theta.cos();
            self.ph_sin[i] = theta.sin();
            self.part_hz[i] = f;
            self.n_active = i + 1;
        }
        self.fc_ratio = (spec.fc_loud / spec.fc_soft).max(1.0);

        // ---- dynamics ------------------------------------------------------
        // Only the velocity half is latched. `brightness` is a patch control a
        // host will automate, so it is applied at block rate in
        // `update_spectrum` rather than frozen here.
        self.vel_dyn = 0.25 + 0.75 * vel;
        // Reeds and brass change colour hugely between pp and ff; jets far less.
        self.dyn_floor = if is_reed_or_brass(p.kind) { 0.35 } else { 0.7 };
        // Air jets get most of their dynamic range from level, reeds from timbre.
        let level_law = if is_reed_or_brass(p.kind) {
            0.35 + 0.65 * vel
        } else {
            0.25 + 0.75 * vel * vel.sqrt().max(0.0)
        };
        self.out_gain = level_law * spec.level;

        // ---- envelopes -----------------------------------------------------
        let atk = (p.attack.clamp(0.002, 2.0) * spec.attack_rel).clamp(0.002, 2.0);
        let rel = (p.release.clamp(0.005, 4.0) * spec.release_rel).clamp(0.005, 4.0);
        // Exponential approach to 1.05 reaches 1.0 in exactly `atk` seconds.
        self.atk_coeff = 1.0 - (-3.04 / (atk * sr).max(1.0)).exp();
        self.rel_coeff = (-9.2 / (rel * sr).max(1.0)).exp();
        self.stage = Stage::Attack;
        self.env = 0.0;

        self.onset = 1.0;
        self.onset_coeff = (-3.0 / (spec.chiff_time * sr).max(1.0)).exp();
        // Harder attacks scoop further; a soft entrance barely bends at all.
        self.scoop = 1.0;
        self.scoop_coeff = (-3.0 / (spec.scoop_time * sr).max(1.0)).exp();
        self.scoop_depth = -(spec.scoop_cents * (0.4 + 0.6 * vel) * rng.range(0.7, 1.3)) / 1200.0
            * core::f32::consts::LN_2;
        // Store as a fractional frequency deviation (small-angle exp).
        self.scoop_depth = self.scoop_depth.clamp(-0.06, 0.0);

        // ---- vibrato -------------------------------------------------------
        let rate = (p.vibrato_rate.clamp(0.1, 14.0)) * rng.range(0.93, 1.07);
        self.lfo_k = 2.0 * (core::f32::consts::PI * rate / sr).sin();
        let ph = rng.range(0.0, TAU);
        self.lfo_s = ph.sin();
        self.lfo_c = ph.cos();
        let depth = p.vibrato_depth.clamp(0.0, 1.0);
        self.vib_pitch = spec.vib_pitch * depth;
        self.vib_amp = spec.vib_amp * depth;
        self.vib_delay_left =
            ((p.vibrato_delay.clamp(0.0, 5.0) * rng.range(0.8, 1.25)) * sr) as u32;
        self.vib_ramp = 0.0;
        self.vib_ramp_inc = 1.0 / (0.5 * sr).max(1.0);

        // ---- breath --------------------------------------------------------
        // Kill everything below the instrument's practical range so the noise
        // never turns into low-frequency rumble.
        self.hp.highpass(280.0, 0.7, sr);
        // The jet-noise band rides on the playing frequency: this is what makes
        // the air move with the note instead of sitting behind it as hiss.
        let track = (spec.breath_track * self.f0).clamp(250.0, sr * 0.44);
        self.bp_tone.bandpass(track, 1.4, sr);
        self.bp_air
            .bandpass(spec.breath_air.min(sr * 0.44), 0.9, sr);
        self.breath_jitter = rng.range(0.82, 1.2);

        // ---- breath-pressure tremor ---------------------------------------
        self.tremor_a.set_cutoff(6.0, sr);
        self.tremor_b.set_cutoff(4.0, sr);
        // Normalise the cascade to unit variance. This is NOT the product of the
        // two one-poles' individual variance ratios: that identity only holds if
        // the signal arriving at the second pole is white, and after the first
        // pole it emphatically is not. The correct figure is the energy of the
        // cascaded impulse response,
        //     sum h[n]^2  =  e1*e2 / (2*(e1 + e2)),   e = 2*pi*fc/sr,
        // which at 6 Hz / 4 Hz is about 78x larger than the product form. Using
        // the product drove the tremor 80x (at 44.1 kHz) to 160x (at 192 kHz)
        // past its own +/-1.5 clamp, so it saturated on ~99% of samples: a
        // hard-limited ~5 Hz random square wave on pitch and amplitude instead
        // of the intended slow wander, and rate-dependent into the bargain.
        let e1 = core::f32::consts::TAU * 6.0 / sr;
        let e2 = core::f32::consts::TAU * 4.0 / sr;
        let cascade_std = (e1 * e2 / (2.0 * (e1 + e2))).max(1e-12).sqrt();
        // The driving noise is uniform on [-1, 1), so its std is 1/sqrt(3);
        // sqrt(3) / cascade_std therefore lands the tremor on unit variance and
        // the clamp goes back to being a safety rail rather than a waveshaper.
        self.tremor_gain = (1.732_050_8 / cascade_std).min(1.0e5);
        let tr = p.tremor.clamp(0.0, 1.0);
        self.tremor_pitch = 0.0018 * tr;
        self.tremor_amp = 0.06 * tr;

        self.ctl_counter = 0;
        self.update_spectrum(p);
    }

    pub fn note_off(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
            // The onset chiff is an attack transient; it must not outlive the note.
            self.onset = 0.0;
        }
    }

    pub fn is_active(&self) -> bool {
        self.stage != Stage::Idle
    }

    pub fn reset(&mut self) {
        self.stage = Stage::Idle;
        self.env = 0.0;
        self.onset = 0.0;
        self.scoop = 0.0;
        self.phase = 0.0;
        self.n_active = 0;
        self.bend = 1.0;
        self.vib_ramp = 0.0;
        self.vib_delay_left = 0;
        self.lfo_s = 0.0;
        self.lfo_c = 1.0;
        self.a_sin = [0.0; MAX_PARTIALS];
        self.a_cos = [0.0; MAX_PARTIALS];
        self.hp.reset();
        self.bp_tone.reset();
        self.bp_air.reset();
        self.tremor_a.reset();
        self.tremor_b.reset();
        for b in &mut self.bodies {
            b.reset();
        }
        self.ctl_counter = 0;
    }

    /// Block-rate: apply the dynamic-dependent excitation low-pass to the fixed
    /// source spectrum, renormalise, and refresh the breath gains.
    fn update_spectrum(&mut self, p: &WindParams) {
        let spec = self.spec;
        // Playing dynamic = velocity (fixed for the note) x brightness (read
        // live, so host automation of the patch control is actually audible)
        // x the amplitude envelope, so a note brightens as it speaks and
        // darkens as it is released â€” the brass "bloom".
        let base_dyn = (self.vel_dyn * (0.4 + 1.2 * p.brightness.clamp(0.0, 1.0))).clamp(0.0, 1.0);
        let dynamic =
            (base_dyn * (self.dyn_floor + (1.0 - self.dyn_floor) * self.env)).clamp(0.0, 1.0);
        // Never let the corner fall below the fundamental: a player blows harder
        // for high notes, and this also keeps the normalisation well-conditioned.
        let fc = (spec.fc_soft * self.fc_ratio.powf(dynamic))
            .max(self.f0 * 1.6)
            .clamp(20.0, self.sample_rate);
        let inv_fc = 1.0 / fc;

        let mut sum_sq = 0.0f32;
        for i in 0..self.n_active {
            let r = self.part_hz[i] * inv_fc;
            let d = 1.0 + r * r;
            let lp = match spec.fc_order {
                1 => 1.0 / d,
                2 => 1.0 / (d * d),
                _ => 1.0 / (d * d * d),
            };
            let a = self.base_amp[i] * lp;
            sum_sq += a * a;
            self.a_sin[i] = a * self.ph_cos[i];
            self.a_cos[i] = a * self.ph_sin[i];
        }
        // Random-phase partials sum to an RMS of sqrt(sum a^2 / 2).
        let norm = (TARGET_RMS / (0.5 * sum_sq).sqrt().max(1e-7)).min(30.0);
        for i in 0..self.n_active {
            self.a_sin[i] *= norm;
            self.a_cos[i] *= norm;
        }

        let b = p.breath.clamp(0.0, 1.0) * spec.breath_scale * self.breath_jitter;
        // 0.23 puts the default (breath = 0.28, scale 1.0) at roughly 6% of the
        // tone's RMS: audible as air, nowhere near hiss.
        self.breath_sustain = 0.23 * b;
        self.breath_chiff = self.breath_sustain * spec.chiff;
    }

    pub fn render(&mut self, p: &WindParams) -> f32 {
        if self.stage == Stage::Idle {
            return 0.0;
        }

        if self.ctl_counter == 0 {
            self.update_spectrum(p);
            self.ctl_counter = CONTROL_INTERVAL;
        }
        self.ctl_counter -= 1;

        // Vibrato: magic-circle quadrature oscillator, amplitude-stable and two
        // multiplies per sample, so vibrato can be applied per sample without a
        // second sine call.
        self.lfo_s += self.lfo_k * self.lfo_c;
        self.lfo_c -= self.lfo_k * self.lfo_s;
        if self.vib_delay_left > 0 {
            self.vib_delay_left -= 1;
        } else {
            self.vib_ramp = (self.vib_ramp + self.vib_ramp_inc).min(1.0);
        }
        let vib = self.lfo_s.clamp(-1.2, 1.2) * self.vib_ramp;

        // Slow breath-pressure wander.
        let tremor = (self
            .tremor_b
            .process(self.tremor_a.process(self.noise_rng.bipolar()))
            * self.tremor_gain)
            .clamp(-1.5, 1.5);

        // Amplitude envelope.
        match self.stage {
            Stage::Attack => {
                self.env += (1.05 - self.env) * self.atk_coeff;
                if self.env >= 1.0 {
                    self.env = 1.0;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Release => {
                self.env *= self.rel_coeff;
                if self.env < 1.0e-4 {
                    self.env = 0.0;
                    self.stage = Stage::Idle;
                }
            }
            _ => {}
        }
        self.onset *= self.onset_coeff;
        self.scoop *= self.scoop_coeff;
        // Flush to zero well before these reach the denormal range. Without
        // this they never actually get there: once `x * coeff` differs from `x`
        // by less than half a denormal ULP the multiply rounds back to `x`, so
        // both quantities park on a denormal for the entire remaining life of
        // every note. That is two denormal multiplies per sample per voice
        // forever, which on x86 without flush-to-zero costs about two orders of
        // magnitude more than the normal path. -240 dB is inaudible: `onset`
        // scales the chiff and `scoop` a <=6% pitch bend.
        if self.onset < 1.0e-12 {
            self.onset = 0.0;
        }
        if self.scoop < 1.0e-12 {
            self.scoop = 0.0;
        }

        // Instantaneous frequency: vibrato + pressure wander + attack scoop.
        let fmul = (1.0
            + vib * self.vib_pitch
            + tremor * self.tremor_pitch
            + self.scoop * self.scoop_depth)
            * self.bend;
        let f = (self.f0 * fmul).clamp(8.0, self.sample_rate * 0.45);
        self.phase += TAU * f / self.sample_rate;
        if self.phase >= TAU {
            self.phase -= TAU;
        }

        // Partial sum via the Chebyshev recurrence for sin(nÏ†) and cos(nÏ†).
        let (s1, c1) = self.phase.sin_cos();
        let two_c = 2.0 * c1;
        let (mut s_prev, mut s_cur) = (0.0f32, s1);
        let (mut c_prev, mut c_cur) = (1.0f32, c1);
        let mut tone = 0.0f32;
        for i in 0..self.n_active {
            tone += self.a_sin[i] * s_cur + self.a_cos[i] * c_cur;
            let s_next = two_c * s_cur - s_prev;
            s_prev = s_cur;
            s_cur = s_next;
            let c_next = two_c * c_cur - c_prev;
            c_prev = c_cur;
            c_cur = c_next;
        }

        // Breath: band-limited, pitch-tracking, flow-gated, onset-weighted.
        let n = self.hp.process(self.noise_rng.bipolar());
        let noise = self.bp_tone.process(n) * 0.8 + self.bp_air.process(n) * 0.45;
        // Turbulence in a real jet is modulated by the acoustic flow, so the air
        // pulses at the note frequency. This is the difference between "breath"
        // and "static" more than the spectrum is.
        let flow = 0.55 + 0.45 * (0.5 + 0.5 * s1);
        let breath_level = self.breath_sustain * self.env + self.breath_chiff * self.onset;
        // Saturate the air on its own before it meets the tone. On the two
        // breathiest kinds (shakuhachi muraiki, pan flute) `breath = 1` puts the
        // onset chiff at 5-6x the sustained level, which reached 3.0 at the
        // output clipper - i.e. straight through the cubic's +/-1.5 clamp and
        // into hard clipping, which crushes the tone along with the noise.
        // Limiting the noise path by itself is inaudible (saturated noise is
        // still noise) and leaves the partial sum untouched.
        let air = soft_clip(noise * flow * breath_level);

        let amp_mod = (1.0 + self.vib_amp * vib + self.tremor_amp * tremor).clamp(0.15, 1.6);
        let y = (tone * self.env * amp_mod * (1.0 + self.spec.overshoot * self.onset) + air)
            * self.out_gain;
        let y = soft_clip(self.bodies[self.body_index].process(y));

        if !y.is_finite() {
            // Cannot happen with bounded inputs, but a single NaN in a filter
            // state would otherwise poison the voice forever.
            self.reset();
            return 0.0;
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::dominant_bin;

    fn render_note(
        kind: WindKind,
        freq: f32,
        sr: f32,
        secs: f32,
        tweak: impl Fn(&mut WindParams),
    ) -> Vec<f32> {
        let mut p = WindParams::default();
        p.kind = kind;
        tweak(&mut p);
        let mut v = WindVoice::new(sr);
        let mut rng = Rng::new(0xA11CE);
        v.note_on(freq, 0.8, &p, &mut rng);
        let n = (sr * secs) as usize;
        (0..n).map(|_| v.render(&p)).collect()
    }

    fn peak(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0f32, |m, &x| m.max(x.abs()))
    }

    fn rms(buf: &[f32]) -> f32 {
        (buf.iter().map(|&x| x * x).sum::<f32>() / buf.len().max(1) as f32).sqrt()
    }

    #[test]
    fn every_kind_is_audible_and_bounded() {
        for &k in WindKind::ALL {
            for &f in &[131.0f32, 262.0, 523.0, 1047.0] {
                let buf = render_note(k, f, 48000.0, 1.0, |_| {});
                assert!(
                    buf.iter().all(|x| x.is_finite()),
                    "{} @ {} Hz produced a non-finite sample",
                    k.name(),
                    f
                );
                let pk = peak(&buf);
                assert!(
                    pk > 0.02,
                    "{} @ {} Hz is inaudible: peak {}",
                    k.name(),
                    f,
                    pk
                );
                assert!(pk <= 1.5, "{} @ {} Hz overflows: peak {}", k.name(), f, pk);
            }
        }
    }

    #[test]
    fn bounded_at_extreme_params_and_rates() {
        for &sr in &[44100.0f32, 48000.0, 96000.0, 192000.0] {
            for &f in &[20.0f32, 55.0, 440.0, 3000.0, 8000.0] {
                for &k in WindKind::ALL {
                    for &vel in &[0.0f32, 1.0] {
                        let mut p = WindParams::default();
                        p.kind = k;
                        p.breath = 1.0;
                        p.brightness = 1.0;
                        p.vibrato_depth = 1.0;
                        p.vibrato_rate = 14.0;
                        p.vibrato_delay = 0.0;
                        p.tremor = 1.0;
                        p.attack = 0.002;
                        p.release = 0.005;
                        let mut v = WindVoice::new(sr);
                        let mut rng = Rng::new(3);
                        v.note_on(f, vel, &p, &mut rng);
                        for i in 0..(sr as usize / 5) {
                            let y = v.render(&p);
                            assert!(
                                y.is_finite() && y.abs() <= 1.5,
                                "{} sr={} f={} vel={} sample {} = {}",
                                k.name(),
                                sr,
                                f,
                                vel,
                                i,
                                y
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn goes_inactive_after_note_off() {
        for &k in WindKind::ALL {
            let p = WindParams {
                kind: k,
                ..Default::default()
            };
            let mut v = WindVoice::new(48000.0);
            let mut rng = Rng::new(11);
            v.note_on(330.0, 0.9, &p, &mut rng);
            for _ in 0..9600 {
                v.render(&p);
            }
            assert!(v.is_active(), "{} died before note_off", k.name());
            v.note_off();
            let mut n = 0;
            while v.is_active() && n < 48000 {
                v.render(&p);
                n += 1;
            }
            assert!(
                !v.is_active(),
                "{} still active 1 s after note_off",
                k.name()
            );
            // And it must be silent afterwards.
            assert_eq!(v.render(&p), 0.0);
        }
    }

    #[test]
    fn pitch_lands_on_a_harmonic_of_the_requested_note() {
        const SR: f32 = 48000.0;
        const N: usize = 16384;
        for &k in WindKind::ALL {
            for &f in &[220.0f32, 440.0] {
                let buf = render_note(k, f, SR, 1.0, |p| {
                    p.vibrato_depth = 0.0;
                    p.tremor = 0.0;
                });
                // Skip the attack so the chiff does not smear the spectrum.
                let win = &buf[8192..8192 + N];
                let bin = dominant_bin(win) as f32;
                let bin_hz = SR / N as f32;
                let fundamental = f / bin_hz;
                let err = (1..=8)
                    .map(|h| (bin - fundamental * h as f32).abs())
                    .fold(f32::MAX, f32::min);
                assert!(
                    err <= 2.0,
                    "{} @ {} Hz: dominant bin {} is not a harmonic (fundamental bin {:.1})",
                    k.name(),
                    f,
                    bin,
                    fundamental
                );
            }
        }
    }

    #[test]
    fn air_jets_put_their_energy_in_the_fundamental() {
        const SR: f32 = 48000.0;
        const N: usize = 16384;
        // Flue instruments are near-sinusoidal, so the fundamental must win.
        for &k in &[
            WindKind::Flute,
            WindKind::Piccolo,
            WindKind::PanFlute,
            WindKind::Recorder,
            WindKind::Ocarina,
            WindKind::Whistle,
        ] {
            let f = 440.0;
            let buf = render_note(k, f, SR, 1.0, |p| {
                p.vibrato_depth = 0.0;
                p.tremor = 0.0;
            });
            let bin = dominant_bin(&buf[8192..8192 + N]) as f32;
            let expect = f / (SR / N as f32);
            assert!(
                (bin - expect).abs() <= 2.0,
                "{}: dominant bin {}, expected ~{:.1}",
                k.name(),
                bin,
                expect
            );
        }
    }

    #[test]
    fn clarinet_suppresses_even_harmonics() {
        // The defining acoustic property: at 220 Hz the 2nd and 4th partials
        // must sit far below the 1st, 3rd and 5th.
        const SR: f32 = 48000.0;
        const N: usize = 16384;
        let buf = render_note(WindKind::Clarinet, 220.0, SR, 1.0, |p| {
            p.vibrato_depth = 0.0;
            p.tremor = 0.0;
            p.breath = 0.0;
        });
        let mag = crate::fft::magnitude_spectrum(&buf[8192..8192 + N]);
        let bin_hz = SR / N as f32;
        let at = |h: usize| {
            let c = (220.0 * h as f32 / bin_hz).round() as usize;
            mag[c - 1..=c + 1].iter().fold(0.0f32, |m, &x| m.max(x))
        };
        let odd = at(1).max(at(3)).max(at(5));
        let even = at(2).max(at(4));
        assert!(
            even < odd * 0.35,
            "clarinet even partials not suppressed: odd {} vs even {}",
            odd,
            even
        );
        // A flute at the same pitch must NOT show that suppression, proving the
        // effect is the clarinet model and not an artefact of the synthesis.
        let fbuf = render_note(WindKind::Flute, 220.0, SR, 1.0, |p| {
            p.vibrato_depth = 0.0;
            p.tremor = 0.0;
            p.breath = 0.0;
        });
        let fmag = crate::fft::magnitude_spectrum(&fbuf[8192..8192 + N]);
        let fat = |h: usize| {
            let c = (220.0 * h as f32 / bin_hz).round() as usize;
            fmag[c - 1..=c + 1].iter().fold(0.0f32, |m, &x| m.max(x))
        };
        assert!(fat(2) > fat(1) * 0.05, "flute lost its 2nd partial");
    }

    #[test]
    fn breath_noise_stays_subtle() {
        // The user's complaint was static behind the note. Noise is uncorrelated
        // with the tone, so its energy is the difference of the two RMS squares.
        const SR: f32 = 48000.0;
        for &k in WindKind::ALL {
            let dry = render_note(k, 392.0, SR, 1.2, |p| {
                p.breath = 0.0;
                p.tremor = 0.0;
                p.vibrato_depth = 0.0;
            });
            let wet = render_note(k, 392.0, SR, 1.2, |p| {
                p.tremor = 0.0;
                p.vibrato_depth = 0.0;
            });
            // Measure the sustain only; the chiff is supposed to be loud.
            let a = rms(&dry[24000..]);
            let b = rms(&wet[24000..]);
            let noise = (b * b - a * a).max(0.0).sqrt();
            assert!(
                noise < 0.35 * a,
                "{}: sustained breath is {:.1}% of the tone, too hissy",
                k.name(),
                100.0 * noise / a.max(1e-9)
            );
        }
    }

    #[test]
    fn brass_brightens_with_dynamics() {
        // "Brassiness": at ff a trumpet's spectral centroid must climb far above
        // its pp value, and by much more than a flute's does.
        const SR: f32 = 48000.0;
        const N: usize = 16384;
        let centroid = |buf: &[f32]| {
            // Hann window: without it, rectangular-window leakage puts a 1/f
            // skirt across every bin and swamps the measurement.
            let win: Vec<f32> = buf[8192..8192 + N]
                .iter()
                .enumerate()
                .map(|(i, &x)| {
                    x * 0.5 * (1.0 - (core::f32::consts::TAU * i as f32 / N as f32).cos())
                })
                .collect();
            let mag = crate::fft::magnitude_spectrum(&win);
            let num: f32 = mag.iter().enumerate().map(|(i, &m)| i as f32 * m).sum();
            let den: f32 = mag.iter().sum::<f32>().max(1e-9);
            num / den
        };
        let play = |k: WindKind, vel: f32, bright: f32| {
            let mut p = WindParams::default();
            p.kind = k;
            p.brightness = bright;
            p.vibrato_depth = 0.0;
            p.tremor = 0.0;
            p.breath = 0.0;
            let mut v = WindVoice::new(SR);
            let mut rng = Rng::new(5);
            v.note_on(233.0, vel, &p, &mut rng);
            let buf: Vec<f32> = (0..(SR as usize)).map(|_| v.render(&p)).collect();
            centroid(&buf)
        };
        for &k in &[WindKind::Trumpet, WindKind::Trombone, WindKind::FrenchHorn] {
            let soft = play(k, 0.15, 0.1);
            let loud = play(k, 1.0, 1.0);
            assert!(
                loud > soft * 2.0,
                "{}: centroid only moved {:.0} -> {:.0}",
                k.name(),
                soft,
                loud
            );
        }
        let fsoft = play(WindKind::Flute, 0.15, 0.1);
        let floud = play(WindKind::Flute, 1.0, 1.0);
        let tsoft = play(WindKind::Trumpet, 0.15, 0.1);
        let tloud = play(WindKind::Trumpet, 1.0, 1.0);
        assert!(
            tloud / tsoft > floud / fsoft,
            "trumpet should brighten far more than a flute ({:.2} vs {:.2})",
            tloud / tsoft,
            floud / fsoft
        );
    }

    #[test]
    fn note_on_fully_reinitialises_a_stolen_voice() {
        let p = WindParams::default();
        // Fresh voice.
        let mut fresh = WindVoice::new(48000.0);
        let mut r1 = Rng::new(77);
        fresh.note_on(440.0, 0.7, &p, &mut r1);
        let a: Vec<f32> = (0..4800).map(|_| fresh.render(&p)).collect();

        // Same voice re-used mid-ring from a different, louder note.
        let mut reused = WindVoice::new(48000.0);
        let mut r0 = Rng::new(999);
        let loud = WindParams {
            kind: WindKind::Trombone,
            breath: 1.0,
            ..Default::default()
        };
        reused.note_on(98.0, 1.0, &loud, &mut r0);
        for _ in 0..2000 {
            reused.render(&loud);
        }
        let mut r2 = Rng::new(77);
        reused.note_on(440.0, 0.7, &p, &mut r2);
        let b: Vec<f32> = (0..4800).map(|_| reused.render(&p)).collect();

        for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
            assert!(
                (x - y).abs() < 1e-6,
                "stolen voice carried state over at sample {}: {} vs {}",
                i,
                x,
                y
            );
        }
    }

    #[test]
    fn onset_is_breathier_than_the_sustain() {
        // The chiff must actually be a chiff: much more noise at the start.
        for &k in &[WindKind::Flute, WindKind::PanFlute, WindKind::Recorder] {
            let dry = render_note(k, 523.0, 48000.0, 0.8, |p| {
                p.breath = 0.0;
                p.tremor = 0.0;
                p.vibrato_depth = 0.0;
            });
            let wet = render_note(k, 523.0, 48000.0, 0.8, |p| {
                p.tremor = 0.0;
                p.vibrato_depth = 0.0;
            });
            let noise_in = |a: &[f32], b: &[f32]| {
                let (ra, rb) = (rms(a), rms(b));
                (rb * rb - ra * ra).max(0.0).sqrt()
            };
            let early = noise_in(&dry[0..1200], &wet[0..1200]);
            let late = noise_in(&dry[20000..], &wet[20000..]);
            assert!(
                early > late * 3.0,
                "{}: onset noise {} is not louder than sustain noise {}",
                k.name(),
                early,
                late
            );
        }
    }
}
