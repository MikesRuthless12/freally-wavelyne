//! Modal synthesis for struck objects — bells, bars, tines, pans and drums.
//!
//! A wavetable through a filter cannot sound like a bell, because a bell is not
//! harmonic. What identifies these instruments to the ear is the *set of ratios*
//! between their partials and the fact that each partial decays at its own rate.
//! So instead of an oscillator we sum a bank of exponentially-decaying resonant
//! modes (`resonator::Mode`), one per measured partial of the real object.
//!
//! The four things that make this read as "real" rather than "synth":
//!
//! 1. **Inharmonic ratios taken from the physics.** A free-free metal bar rings
//!    at 1 : 2.756 : 5.404 : 8.933 (Rayleigh's solution for a free bar), which is
//!    why a glockenspiel is clangorous. A marimba bar has its first overtone
//!    tuned *down* to exactly 4x by undercutting the arch; a xylophone bar is
//!    undercut to 3x. That single ratio is the whole difference between the two
//!    instruments. A tuned church bell carries hum 0.5, prime 1.0, tierce 1.2,
//!    quint 1.5, nominal 2.0 — the tierce is a minor third, which is why every
//!    bell in the world sounds like it is in a minor key.
//! 2. **Per-partial decay.** High modes radiate and damp faster than low ones in
//!    every struck object. This is what makes the attack bright and the tail pure.
//! 3. **Fixed body resonances.** The wooden box of a kalimba, the kettle of a
//!    timpano, the case of a music box: these sit at fixed frequencies and do not
//!    move with the played note. Modelled as peaking biquads after the mode bank.
//! 4. **Strike-dependent excitation.** A hard mallet couples energy into the high
//!    modes; a soft one does not. Velocity therefore changes timbre, not just
//!    level. Plus a few cents of per-note detune and amplitude jitter so repeated
//!    strikes are not bit-identical.
//!
//! Everything is fixed-size: no allocation happens outside `new()`.

use crate::resonator::{Biquad, Mode};
use crate::rng::Rng;
use core::f32::consts::PI;

/// Upper bound on simultaneous partials, for CPU. A church bell uses 12, a
/// gong 22, a kalimba 4.
const MAX_MODES: usize = 24;
/// Upper bound on fixed body/formant resonances.
const MAX_BODY: usize = 3;

/// The struck instruments this module covers. Each selects a different partial
/// table, decay law and body resonance set; the voice itself is shared.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ModalKind {
    ChurchBell,
    TubularBell,
    HandBell,
    Glockenspiel,
    Celesta,
    MusicBox,
    #[default]
    Marimba,
    Xylophone,
    Vibraphone,
    Kalimba,
    Steelpan,
    Gong,
    Handpan,
    Timpani,
}

impl ModalKind {
    /// Every variant, in a stable order (used by the preset browser and tests).
    pub const ALL: &'static [ModalKind] = &[
        ModalKind::ChurchBell,
        ModalKind::TubularBell,
        ModalKind::HandBell,
        ModalKind::Glockenspiel,
        ModalKind::Celesta,
        ModalKind::MusicBox,
        ModalKind::Marimba,
        ModalKind::Xylophone,
        ModalKind::Vibraphone,
        ModalKind::Kalimba,
        ModalKind::Steelpan,
        ModalKind::Gong,
        ModalKind::Handpan,
        ModalKind::Timpani,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            ModalKind::ChurchBell => "Church Bell",
            ModalKind::TubularBell => "Tubular Bell",
            ModalKind::HandBell => "Hand Bell",
            ModalKind::Glockenspiel => "Glockenspiel",
            ModalKind::Celesta => "Celesta",
            ModalKind::MusicBox => "Music Box",
            ModalKind::Marimba => "Marimba",
            ModalKind::Xylophone => "Xylophone",
            ModalKind::Vibraphone => "Vibraphone",
            ModalKind::Kalimba => "Kalimba",
            ModalKind::Steelpan => "Steel Pan",
            ModalKind::Gong => "Gong",
            ModalKind::Handpan => "Handpan",
            ModalKind::Timpani => "Timpani",
        }
    }
}

// ---------------------------------------------------------------------------
// Partial tables
// ---------------------------------------------------------------------------
//
// Each entry is (frequency ratio to the played pitch, relative amplitude,
// decay multiplier applied to the kind's base T60). Sources are noted per table.

/// Tuned "Hemony" bell series. The five principal partials of a well-tuned
/// change-ringing bell are hum 0.5, prime 1.0, tierce 1.2 (a minor third),
/// quint 1.5 and nominal 2.0; above that the upper partials run roughly 2.5,
/// 3.0, 4.2, 5.4 (a standard acoustics textbook, its chapter on bells). The hum rings
/// longest, which is why a bell's tail sinks an octave below the strike note.
static CHURCH_BELL: &[(f32, f32, f32)] = &[
    (0.500, 0.70, 1.70),
    (1.000, 1.00, 1.30),
    (1.200, 0.90, 1.00),
    (1.500, 0.50, 0.80),
    (2.000, 1.00, 0.72),
    (2.500, 0.40, 0.55),
    (3.000, 0.35, 0.45),
    (4.200, 0.28, 0.32),
    (5.400, 0.20, 0.24),
    (6.800, 0.14, 0.18),
    (8.200, 0.10, 0.13),
    (10.50, 0.07, 0.09),
];

/// Orchestral chimes. The tube's modes 4/5/6 are tuned by cutting the tube to
/// near 2 : 3 : 4, so the ear reconstructs a fundamental that is barely present
/// in the spectrum — the played pitch here *is* that missing fundamental. The
/// next tube modes fall around 5.4 and 6.8, giving the hollow metallic sheen.
static TUBULAR_BELL: &[(f32, f32, f32)] = &[
    (1.000, 0.14, 1.20),
    (2.000, 1.00, 1.00),
    (3.000, 0.90, 0.88),
    (4.160, 0.85, 0.78),
    (5.430, 0.40, 0.60),
    (6.790, 0.30, 0.50),
    (8.210, 0.20, 0.40),
    (9.750, 0.15, 0.30),
    (11.40, 0.10, 0.25),
    (13.20, 0.07, 0.20),
];

/// English handbell. Unlike a tower bell it is tuned with the first overtone a
/// twelfth above the fundamental and the second two octaves plus a fifth —
/// roughly 1 : 3 : 6 — which is why handbells sound sweet rather than minor.
static HAND_BELL: &[(f32, f32, f32)] = &[
    (1.000, 1.00, 1.40),
    (3.000, 0.75, 0.90),
    (6.000, 0.45, 0.60),
    (8.900, 0.30, 0.42),
    (11.20, 0.20, 0.32),
    (14.60, 0.13, 0.24),
    (18.00, 0.09, 0.18),
    (22.50, 0.06, 0.14),
];

/// Ideal free-free bar: 1 : 2.756 : 5.404 : 8.933 : 13.34 : 18.64 (the classical
/// transverse-vibration solution). Glockenspiel bars are left untuned, so they
/// keep these ratios verbatim — that is the source of the "clang".
static FREE_BAR: &[(f32, f32, f32)] = &[
    (1.000, 1.00, 1.00),
    (2.756, 0.55, 0.55),
    (5.404, 0.30, 0.35),
    (8.933, 0.18, 0.22),
    (13.34, 0.10, 0.16),
    (18.64, 0.06, 0.12),
];

/// Celesta: same steel-plate ratios as the glockenspiel but struck with felt,
/// so the upper modes are barely excited, and damped by wooden resonator boxes.
static CELESTA: &[(f32, f32, f32)] = &[
    (1.000, 1.00, 1.00),
    (2.756, 0.30, 0.50),
    (5.404, 0.12, 0.30),
    (8.933, 0.05, 0.20),
    (13.34, 0.02, 0.15),
];

/// Cantilever (clamped-free) bar: 1 : 6.267 : 17.55 : 34.39 : 56.84. A music-box
/// comb tooth and a kalimba tine are both cantilevers, which is why they share
/// that huge gap between the fundamental and the first overtone.
static CANTILEVER: &[(f32, f32, f32)] = &[
    (1.000, 1.00, 1.00),
    (6.267, 0.32, 0.45),
    (17.55, 0.12, 0.25),
    (34.39, 0.05, 0.15),
    (56.84, 0.03, 0.10),
];

/// Kalimba tine: the same cantilever series, but a longer softer tine plucked by
/// a thumb barely excites the overtones at all, so it is nearly a pure sine
/// coloured entirely by the wooden box.
static KALIMBA: &[(f32, f32, f32)] = &[
    (1.000, 1.00, 1.00),
    (6.267, 0.18, 0.30),
    (17.55, 0.05, 0.15),
    (34.39, 0.02, 0.10),
];

/// Marimba bar. Arch-undercutting tunes the first overtone to exactly 4x (two
/// octaves) and the second near 9.2x. The tuned overtone is what gives the
/// marimba its round, almost sine-like body.
static MARIMBA: &[(f32, f32, f32)] = &[
    (1.000, 1.00, 1.00),
    (3.990, 0.22, 0.35),
    (9.200, 0.08, 0.20),
    (16.70, 0.04, 0.13),
    (24.50, 0.02, 0.10),
];

/// Xylophone bar. Shallower undercut puts the first overtone at 3x (an octave
/// and a fifth) instead of 4x; that one ratio, plus a much shorter decay, is the
/// entire difference from a marimba.
static XYLOPHONE: &[(f32, f32, f32)] = &[
    (1.000, 1.00, 1.00),
    (2.990, 0.35, 0.30),
    (6.000, 0.14, 0.18),
    (9.900, 0.06, 0.12),
    (14.00, 0.03, 0.08),
];

/// Vibraphone bar. Aluminium, tuned 1 : 4 : 10. Aluminium's internal damping is
/// far lower than rosewood's, hence the multi-second ring.
static VIBRAPHONE: &[(f32, f32, f32)] = &[
    (1.000, 1.00, 1.00),
    (3.990, 0.18, 0.40),
    (10.00, 0.06, 0.22),
    (17.60, 0.03, 0.15),
    (26.00, 0.015, 0.10),
];

/// Steel pan note area. The tuner deliberately drives the first two overtones to
/// the octave and the twelfth (1 : 2 : 3); everything above that is untuned
/// sheet-metal sheen, which is where the shimmer comes from.
static STEELPAN: &[(f32, f32, f32)] = &[
    (1.000, 1.00, 1.00),
    (2.000, 0.70, 0.85),
    (3.000, 0.50, 0.70),
    (4.020, 0.30, 0.50),
    (5.100, 0.22, 0.40),
    (6.400, 0.16, 0.30),
    (8.700, 0.10, 0.22),
    (11.30, 0.06, 0.16),
];

/// Handpan / hang. Tuned like a steel pan (1 : 2 : 3) but the dome is far more
/// carefully damped, so the untuned upper content is much weaker and the note
/// sustains longer and purer.
static HANDPAN: &[(f32, f32, f32)] = &[
    (1.000, 1.00, 1.00),
    (2.000, 0.55, 0.80),
    (3.000, 0.35, 0.65),
    (4.050, 0.15, 0.40),
    (5.200, 0.10, 0.30),
    (6.300, 0.06, 0.22),
    (8.100, 0.04, 0.16),
];

/// Timpano. A bare circular membrane is wildly inharmonic (1 : 1.59 : 2.14 …),
/// but air loading from the kettle drags the principal modes (11)(21)(31)(41)(51)
/// down onto a near-harmonic 1 : 1.5 : 2 : 2.44 : 2.9 — which is why a timpano
/// has a definite pitch at all. The (01) "air" mode near 0.85 is heavily damped.
/// Near-duplicate entries produce the slow beating of a real head.
static TIMPANI: &[(f32, f32, f32)] = &[
    (0.850, 0.35, 0.25),
    (1.000, 1.00, 1.00),
    (1.005, 0.55, 0.95),
    (1.500, 0.80, 0.75),
    (1.507, 0.45, 0.72),
    (1.990, 0.55, 0.55),
    (2.300, 0.25, 0.40),
    (2.440, 0.35, 0.42),
    (2.450, 0.20, 0.40),
    (2.890, 0.22, 0.32),
    (3.320, 0.14, 0.25),
    (3.500, 0.10, 0.22),
    (4.100, 0.07, 0.18),
    (4.950, 0.05, 0.14),
];

/// Tam-tam / gong. A large flat plate has such a dense mode population that no
/// pitch emerges; these ratios are deliberately irrational-looking and closely
/// spaced so that neighbouring modes beat against each other. Decay is long and
/// nearly uniform across the spectrum, which is the gong's signature shimmer.
static GONG: &[(f32, f32, f32)] = &[
    (0.560, 0.65, 1.10),
    (0.780, 0.80, 1.05),
    (1.000, 1.00, 1.00),
    (1.130, 0.85, 0.98),
    (1.470, 0.70, 0.92),
    (1.660, 0.62, 0.88),
    (1.990, 0.58, 0.84),
    (2.210, 0.52, 0.80),
    (2.570, 0.50, 0.75),
    (2.830, 0.46, 0.72),
    (3.210, 0.42, 0.68),
    (3.620, 0.38, 0.64),
    (4.090, 0.34, 0.60),
    (4.550, 0.30, 0.56),
    (5.110, 0.27, 0.52),
    (5.620, 0.24, 0.48),
    (6.240, 0.21, 0.44),
    (6.900, 0.18, 0.40),
    (7.510, 0.15, 0.36),
    (8.240, 0.13, 0.32),
    (9.020, 0.11, 0.28),
    (9.900, 0.09, 0.24),
];

/// Per-kind constants: partial table, fixed body resonances `(Hz, Q, dB)`,
/// timing and excitation character.
struct KindSpec {
    modes: &'static [(f32, f32, f32)],
    body: &'static [(f32, f32, f32)],
    /// T60 of the fundamental at middle C, before the decay parameter.
    base_t60: f32,
    /// Makeup gain after amplitude normalisation.
    gain: f32,
    /// Spectral tilt exponent with the softest mallet / lightest touch …
    tilt_soft: f32,
    /// … and with the hardest. Lower = brighter.
    tilt_hard: f32,
    /// Per-note random detune spread, cents.
    detune_cents: f32,
    /// The damper this instrument has, as a T60 — or `None` when it has none.
    ///
    /// ⛔⛔ **AN INSTRUMENT WITH NO DAMPER MUST NOT HAVE ONE, AND NINE DID.**
    /// Mike, 2026-09-10: *"ensuring that the bells sounded ultra-realistic for
    /// all genres, not like a toy buzzing."* Measured: a **church bell** rang
    /// 3.24 s where its own mode bank is tuned for nine, because releasing the
    /// key engaged a 5 s damper — and nobody dampens a tower bell. You let go
    /// of the rope and it keeps sounding. A gong, orchestra bells, a steel pan
    /// and a handpan were the same; so, less audibly, were a marimba bar, a
    /// xylophone bar, a music-box comb and a kalimba tine.
    ///
    /// ▶ **`Option`, not a long number, and that is the point.** The first fix
    /// gave the undamped kinds a release of 4x their ring — inaudible, but
    /// still a damper, and it left the *question* ("does this instrument have
    /// one?") encoded as a ratio between two floats that nobody had to answer
    /// for a new kind. `None` makes `note_off` a no-op, which is what an
    /// undamped instrument does, and the compiler now asks every future kind.
    ///
    /// ⚠ **Nothing is needed to free the voice.** `render` already retires on
    /// its own peak follower (`age > 128 && env < SILENCE`), which is what the
    /// old "a long release so they still free the voice eventually" note was
    /// worried about and did not need to be.
    damper: Option<f32>,
    /// Mallet/impact noise burst.
    noise_amp: f32,
    noise_freq: f32,
    noise_q: f32,
    noise_t60: f32,
    /// Default tremolo depth (only the vibraphone has a motor).
    tremolo: f32,
}

fn kind_spec(kind: ModalKind) -> KindSpec {
    match kind {
        ModalKind::ChurchBell => KindSpec {
            modes: CHURCH_BELL,
            body: &[(400.0, 1.0, 2.0), (2200.0, 1.2, 2.5)],
            base_t60: 9.0,
            gain: 0.87,
            tilt_soft: 1.4,
            tilt_hard: 0.45,
            detune_cents: 4.0,
            // ⚠ No damper: nothing stops this but time.
            damper: None,
            noise_amp: 0.12,
            noise_freq: 3500.0,
            noise_q: 0.7,
            noise_t60: 0.008,
            tremolo: 0.0,
        },
        ModalKind::TubularBell => KindSpec {
            modes: TUBULAR_BELL,
            body: &[(520.0, 1.0, 2.0), (2800.0, 1.0, 3.0)],
            base_t60: 7.0,
            gain: 0.71,
            tilt_soft: 1.5,
            tilt_hard: 0.50,
            detune_cents: 4.0,
            damper: Some(3.0),
            noise_amp: 0.14,
            noise_freq: 4000.0,
            noise_q: 0.7,
            noise_t60: 0.006,
            tremolo: 0.0,
        },
        ModalKind::HandBell => KindSpec {
            modes: HAND_BELL,
            body: &[(1600.0, 0.9, 3.0)],
            base_t60: 4.0,
            gain: 0.92,
            tilt_soft: 1.4,
            tilt_hard: 0.50,
            detune_cents: 4.0,
            damper: Some(1.2),
            noise_amp: 0.13,
            noise_freq: 5000.0,
            noise_q: 0.7,
            noise_t60: 0.005,
            tremolo: 0.0,
        },
        ModalKind::Glockenspiel => KindSpec {
            modes: FREE_BAR,
            // ⚠ **The body was the ceiling, not the mallet.** Brightness at its
            // maximum moved the centroid 1,856 to 2,105 — 13% — because a body
            // resonance at 3.2 kHz pulls the energy back down whatever the
            // partials do. A glockenspiel's plate resonance sits well above a
            // marimba's wooden one.
            body: &[(5200.0, 0.8, 3.5)],
            base_t60: 2.4,
            gain: 0.77,
            tilt_soft: 1.6,
            tilt_hard: 0.60,
            detune_cents: 2.5,
            // ⚠ No damper: nothing stops this but time.
            damper: None,
            noise_amp: 0.16,
            noise_freq: 6000.0,
            noise_q: 0.7,
            noise_t60: 0.003,
            tremolo: 0.0,
        },
        ModalKind::Celesta => KindSpec {
            modes: CELESTA,
            body: &[(430.0, 1.2, 3.0), (1500.0, 1.0, 2.0)],
            base_t60: 1.6,
            gain: 0.71,
            tilt_soft: 2.2,
            tilt_hard: 1.10,
            detune_cents: 2.5,
            damper: Some(0.30),
            noise_amp: 0.10,
            noise_freq: 2200.0,
            noise_q: 0.6,
            noise_t60: 0.006,
            tremolo: 0.0,
        },
        ModalKind::MusicBox => KindSpec {
            modes: CANTILEVER,
            body: &[(1200.0, 1.0, 4.0), (3000.0, 0.9, 2.5)],
            base_t60: 1.4,
            gain: 0.77,
            tilt_soft: 1.5,
            tilt_hard: 0.70,
            detune_cents: 3.0,
            // ⚠ No damper: nothing stops this but time.
            damper: None,
            noise_amp: 0.18,
            noise_freq: 3500.0,
            noise_q: 0.6,
            noise_t60: 0.004,
            tremolo: 0.0,
        },
        ModalKind::Marimba => KindSpec {
            modes: MARIMBA,
            // Frame and stand, not the tube — the tube tracks the bar and is
            // already accounted for by the strong tuned fundamental.
            body: &[(220.0, 1.0, 3.0), (900.0, 0.9, -2.0)],
            base_t60: 0.90,
            gain: 0.64,
            tilt_soft: 2.0,
            tilt_hard: 0.90,
            detune_cents: 2.0,
            // ⚠ No damper: nothing stops this but time.
            damper: None,
            noise_amp: 0.14,
            noise_freq: 1400.0,
            noise_q: 0.6,
            noise_t60: 0.006,
            tremolo: 0.0,
        },
        ModalKind::Xylophone => KindSpec {
            modes: XYLOPHONE,
            body: &[(700.0, 0.9, 2.5), (2400.0, 0.8, 3.0)],
            base_t60: 0.45,
            gain: 0.94,
            tilt_soft: 1.4,
            tilt_hard: 0.50,
            detune_cents: 2.0,
            // ⚠ No damper: nothing stops this but time.
            damper: None,
            noise_amp: 0.22,
            noise_freq: 3000.0,
            noise_q: 0.5,
            noise_t60: 0.004,
            tremolo: 0.0,
        },
        ModalKind::Vibraphone => KindSpec {
            modes: VIBRAPHONE,
            body: &[(300.0, 1.0, 2.0), (1200.0, 0.8, -2.0)],
            base_t60: 4.0,
            gain: 0.80,
            tilt_soft: 2.0,
            tilt_hard: 1.00,
            detune_cents: 2.0,
            damper: Some(0.12),
            noise_amp: 0.10,
            noise_freq: 1800.0,
            noise_q: 0.6,
            noise_t60: 0.005,
            tremolo: 0.55,
        },
        ModalKind::Kalimba => KindSpec {
            modes: KALIMBA,
            body: &[(180.0, 1.4, 5.0), (420.0, 1.0, 3.0), (1800.0, 0.8, 2.0)],
            base_t60: 1.1,
            gain: 0.49,
            tilt_soft: 1.8,
            tilt_hard: 0.80,
            detune_cents: 5.0,
            // ⚠ No damper: nothing stops this but time.
            damper: None,
            noise_amp: 0.16,
            noise_freq: 2500.0,
            noise_q: 0.5,
            noise_t60: 0.004,
            tremolo: 0.0,
        },
        ModalKind::Steelpan => KindSpec {
            modes: STEELPAN,
            body: &[(700.0, 0.8, 3.0), (2600.0, 0.9, 3.5)],
            base_t60: 2.2,
            gain: 0.80,
            tilt_soft: 1.3,
            tilt_hard: 0.45,
            detune_cents: 3.0,
            // ⚠ No damper: nothing stops this but time.
            damper: None,
            noise_amp: 0.16,
            noise_freq: 3200.0,
            noise_q: 0.6,
            noise_t60: 0.006,
            tremolo: 0.0,
        },
        ModalKind::Gong => KindSpec {
            modes: GONG,
            body: &[(320.0, 0.7, 2.0), (1800.0, 0.6, 2.5)],
            base_t60: 10.0,
            gain: 1.02,
            tilt_soft: 1.2,
            tilt_hard: 0.40,
            // Large plates are never in tune with themselves; wide scatter is
            // what produces the characteristic slow beating wash.
            detune_cents: 25.0,
            // ⚠ No damper: nothing stops this but time.
            damper: None,
            noise_amp: 0.25,
            noise_freq: 1200.0,
            noise_q: 0.4,
            noise_t60: 0.25,
            tremolo: 0.0,
        },
        ModalKind::Handpan => KindSpec {
            modes: HANDPAN,
            body: &[(140.0, 1.5, 5.0), (600.0, 0.8, 2.0)],
            base_t60: 3.5,
            gain: 0.74,
            tilt_soft: 1.7,
            tilt_hard: 0.70,
            detune_cents: 3.0,
            // ⚠ No damper: nothing stops this but time.
            damper: None,
            noise_amp: 0.12,
            noise_freq: 1500.0,
            noise_q: 0.5,
            noise_t60: 0.010,
            tremolo: 0.0,
        },
        ModalKind::Timpani => KindSpec {
            modes: TIMPANI,
            body: &[(130.0, 1.2, 4.0), (350.0, 0.8, 2.0)],
            base_t60: 2.2,
            gain: 0.75,
            tilt_soft: 2.0,
            tilt_hard: 0.90,
            detune_cents: 8.0,
            damper: Some(0.45),
            noise_amp: 0.20,
            noise_freq: 700.0,
            noise_q: 0.4,
            noise_t60: 0.020,
            tremolo: 0.0,
        },
    }
}

/// Controls for a modal voice. All fields are clamped on use, so out-of-range
/// automation can never destabilise the voice.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ModalParams {
    /// Which instrument's partial table and body to use.
    pub kind: ModalKind,
    /// Multiplies every partial's T60. 1.0 = the real instrument.
    pub decay: f32,
    /// Mallet hardness, 0 = soft yarn (dark), 1 = hard plastic (bright).
    /// Combines with velocity: both must be high to excite the top modes.
    pub brightness: f32,
    /// Stretches the partial ratios away from the table, as a stiff bar does.
    /// 0 = the measured instrument; positive = sharper overtones.
    pub inharmonicity: f32,
    /// Extra high-frequency damping on top of the table's per-partial decay
    /// (a struck object with a hand resting on it). 0 = none.
    pub damping: f32,
    /// Level of the mallet-impact noise transient.
    pub mallet_noise: f32,
    /// Tremolo rate in Hz — the vibraphone's resonator motor.
    pub tremolo_rate: f32,
    /// Tremolo depth, 0..1.
    pub tremolo_depth: f32,
    /// Output level.
    pub level: f32,
}

impl ModalParams {
    /// Factory settings for one instrument, including its motor tremolo.
    pub fn for_kind(kind: ModalKind) -> Self {
        // ⛔⛔ **THIS WAS PER-KIND IN NAME ONLY.** Every mallet came back with
        // `decay: 1.0, brightness: 0.5` and differed solely by its partial
        // table — the same defect the reference bench found in `bowed` and
        // `wind`, where all eight strings and all sixteen winds shared one
        // player.
        //
        // ▶ A yarn mallet on rosewood is dark and it RINGS; a steel bar struck
        // with plastic is the opposite of both. Only the kinds a reference
        // actually measures are moved — the rest keep the values they had,
        // because a number with no measurement behind it is a guess.
        //
        // ⛔⛔ **MEASURED ON VCSL, CC0** (2026-12-05; the legal register's
        // *tuning constants* flag). These two were first set in September 2026
        // against another DAW's bundled recordings, which the owner's rules
        // forbid in any statistic; they were measured again on the Versilian
        // Community Sample Library's marimba and glockenspiel with the same
        // descriptors (`tests/reference_piano.rs`, `zz_vcsl_marimba_and_glockenspiel`,
        // ours swept at the same pitches):
        // - **Marimba** (15 notes, G3 to C5): t20 **1,170 ms**, centroid at
        //   15 ms **680 Hz**, knee 0.53. Ours reaches t20 1,240 at decay 4.0 and
        //   930 at 3.0, so **3.6**; brightness barely moves the centroid, and
        //   0.6 is the nearest it gets. ⚠ The knee (the strike quieter than
        //   the bloom 100 ms later, the resonator filling) is beyond these
        //   three figures: ours bottoms out at 1.15.
        // - **Glockenspiel** (18 notes, G5 to C8): centroid **5,266 Hz**, t20
        //   **740 ms**, knee 1.87. Ours peaks at 3,482 Hz with brightness 1.0
        //   and a stretch of **0.25** (0.45 read 3,095), knee 1.75; decay
        //   **2.0** doubles its t20 of 380 ms toward 740.
        // ⚠ `decay` and `brightness` are multipliers over the partial table,
        // so their authority is bounded by it; the glockenspiel also needs its
        // partials STRETCHED, because a struck steel bar is inharmonic and no
        // amount of mallet hardness puts energy in partials the table does not
        // have.
        let (decay, brightness, inharmonicity) = match kind {
            ModalKind::Marimba => (3.6, 0.6, 0.0),
            ModalKind::Glockenspiel => (2.0, 1.0, 0.25),
            _ => (1.0, 0.5, 0.0),
        };
        ModalParams {
            kind,
            decay,
            brightness,
            inharmonicity,
            damping: 0.0,
            mallet_noise: 1.0,
            // Vibraphone motors run roughly 1–10 Hz; ~5.5 Hz is the usual
            // "medium" setting.
            tremolo_rate: 5.5,
            tremolo_depth: kind_spec(kind).tremolo,
            level: 1.0,
        }
    }
}

impl Default for ModalParams {
    fn default() -> Self {
        ModalParams::for_kind(ModalKind::default())
    }
}

/// One struck-object voice: a bank of decaying modes into a fixed body filter.
pub struct ModalVoice {
    sample_rate: f32,
    modes: [Mode; MAX_MODES],
    /// Scratch: target peak amplitude of each mode before normalisation.
    amp: [f32; MAX_MODES],
    /// Scratch: `sin(w)` per mode, needed to convert a target amplitude into the
    /// impulse energy `Mode::strike` expects.
    sinw: [f32; MAX_MODES],
    /// Each live mode's unbent frequency and T60, kept so the bank can be
    /// **retuned while it rings**.
    ///
    /// ⛔⛔ **WITHOUT THESE A BELL COULD NOT BE BENT AT ALL.** `Mode` holds only
    /// its two recursion coefficients, and `c1` folds frequency and decay
    /// together — there is no way back out of it to "the same mode, a semitone
    /// up". These two are the mode's own description, so [`Self::set_bend`] can
    /// re-derive the coefficients from scratch.
    ///
    /// ⚠ **They travel with the retirement swap below.** `render` compacts the
    /// bank by swapping a dead mode to the end; a parallel array that did not
    /// move with it would describe a different mode after the first swap. That
    /// is why `amp` and `sinw` above are *not* maintained here — they are read
    /// only inside `note_on`, before any swap can have happened.
    base_f: [f32; MAX_MODES],
    t60: [f32; MAX_MODES],
    /// The pitch multiplier the bank is currently tuned to. 1.0 is unbent.
    bend: f32,
    n_modes: usize,

    body: [Biquad; MAX_BODY],
    n_body: usize,

    noise_bp: Biquad,
    noise_env: f32,
    noise_coeff: f32,
    noise_gain: f32,
    rng: Rng,

    trem_phase: f32,
    trem_inc: f32,

    releasing: bool,
    rel_gain: f32,
    rel_coeff: f32,
    /// The damper this note was struck with, or `None` for an instrument
    /// that has none — see `KindSpec::damper`.
    damper: Option<f32>,

    env: f32,
    env_coeff: f32,
    age: u32,
    active: bool,
}

/// Output envelope below which a voice is considered finished (~ -76 dB).
const SILENCE: f32 = 1.5e-4;

/// Lowest partial frequency, as a fraction of the sample rate, that a `Mode` can
/// actually represent. Equivalent to a normalised frequency of 1e-3 rad/sample.
///
/// `Mode`'s recursion is built from `cos(w)`, and the entire oscillation lives in
/// `1 - cos(w) = w^2/2`. In f32 the rounding floor of `cos` near 1.0 is one ulp,
/// ~6e-8, so once `w` falls below ~3e-4 that term is pure rounding noise: the
/// conjugate pole pair collapses onto a repeated pole — or, once the independent
/// rounding of `r*r` is taken into account, a genuinely real one — and the
/// impulse response *grows* like `n * r^n` instead of decaying like
/// `r^n * sin(n*w)`. Which of those you get is a silent, sample-rate-dependent
/// lottery, so it survives any test that only sweeps 44.1/48 kHz.
///
/// Measured before this floor existed, against a bank normalised to peak ~1.0:
/// a church bell at 20 Hz reached **207x** at 320 kHz and 143x at 288 kHz, and a
/// gong 200x at 320 kHz — each pinning the soft clipper against full scale for
/// seconds. The previous guard was an absolute 5 Hz floor, which is blind to the
/// sample rate and so stopped being a guard at all above ~256 kHz.
///
/// 1e-3 rad/sample puts `1 - cos(w)` at 5e-7, roughly 8x the f32 rounding floor.
/// In Hz that is 7.0 at 44.1k, 7.6 at 48k, 15.3 at 96k, 30.6 at 192k. Nothing is
/// lost at 44.1/48 kHz: the lowest partial this module can ask for is a church
/// bell hum at the bottom of the pitch clamp, 20 Hz * 0.46 = 9.2 Hz. At 88.2 kHz
/// and above it can drop a sub-30 Hz hum on a bottom-octave note — inaudible
/// content, and a better outcome than a partial rendered at the wrong frequency.
const MIN_MODE_FREQ_RATIO: f32 = 1.0e-3 / (2.0 * PI);

impl ModalVoice {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sanitize_sr(sample_rate);
        let mut v = ModalVoice {
            sample_rate: sr,
            modes: [Mode::default(); MAX_MODES],
            amp: [0.0; MAX_MODES],
            sinw: [0.0; MAX_MODES],
            base_f: [0.0; MAX_MODES],
            t60: [0.0; MAX_MODES],
            bend: 1.0,
            n_modes: 0,
            body: [Biquad::default(); MAX_BODY],
            n_body: 0,
            noise_bp: Biquad::default(),
            noise_env: 0.0,
            noise_coeff: 0.0,
            noise_gain: 0.0,
            rng: Rng::new(0x5EED),
            trem_phase: 0.0,
            trem_inc: 0.0,
            releasing: false,
            rel_gain: 1.0,
            rel_coeff: 1.0,
            damper: None,
            env: 0.0,
            env_coeff: 0.0,
            age: 0,
            active: false,
        };
        v.set_sample_rate(sr);
        v
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sanitize_sr(sr);
        // 100 ms peak-follower release: slower than one cycle of the lowest
        // supported note (20 Hz = 50 ms) so the follower never dips mid-cycle.
        self.env_coeff = (-1.0 / (0.1 * self.sample_rate)).exp();
        self.reset();
    }

    /// Strike the object. Fully re-initialises state, so a stolen voice never
    /// carries ringing from its previous note.
    pub fn note_on(&mut self, freq_hz: f32, velocity: f32, p: &ModalParams, rng: &mut Rng) {
        self.reset();

        let sr = self.sample_rate;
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
        let spec = kind_spec(p.kind);

        // A hard mallet and a hard strike both couple energy into the high
        // modes; the spectral tilt exponent falls as either rises.
        let hardness = (p.brightness.clamp(0.0, 1.0) * 0.55 + vel * 0.45).clamp(0.0, 1.0);
        let tilt = spec.tilt_soft + (spec.tilt_hard - spec.tilt_soft) * hardness;
        // Stiffness stretch, as in a piano's inharmonicity: r -> r^(1+e).
        let stretch = 1.0 + p.inharmonicity.clamp(-1.0, 1.0) * 0.12;
        let decay_scale = p.decay.clamp(0.05, 4.0);
        let extra_damp = p.damping.clamp(0.0, 1.0) * 0.9;
        // Real bars and bells ring shorter the higher they are pitched.
        let pitch_fac = (261.63 / f0).powf(0.35).clamp(0.35, 2.5);
        let nyq = sr * 0.45;

        let mut n = 0usize;
        let mut amp_sum = 0.0f32;
        for &(ratio, amp, dmul) in spec.modes {
            if n >= MAX_MODES {
                break;
            }
            let r = ratio.max(0.01).powf(stretch);
            let detune = (2.0f32).powf(rng.bipolar() * spec.detune_cents / 1200.0);
            let f = f0 * r * detune;
            if !f.is_finite() || f >= nyq || f < 5.0 || f < MIN_MODE_FREQ_RATIO * sr {
                continue;
            }
            // Tilt only attenuates above the fundamental: sub-fundamental
            // partials (a bell's hum) are governed by the table alone.
            let a = amp * r.max(1.0).powf(-tilt) * (1.0 + rng.bipolar() * 0.12);
            if !a.is_finite() || a < 1e-4 {
                continue;
            }
            let t60 =
                (spec.base_t60 * dmul * decay_scale * pitch_fac * r.max(1.0).powf(-extra_damp))
                    .clamp(0.02, 20.0);
            // Mirror of `Mode::set`, clamps included, so these are bit-for-bit
            // the coefficients the recursion will actually run on. (Rust applies
            // no FP contraction or reassociation, so identical expressions on
            // identical inputs give identical results.) Recomputing them buys
            // two things: proof that the poles really are a conjugate pair, and
            // the *realised* pole angle, which is what the strike scaling below
            // has to match.
            let mf = f.clamp(1.0, sr * 0.49);
            let pole_r = (-6.9078f32 / (t60.max(0.001) * sr)).exp();
            let c1 = 2.0 * pole_r * (2.0 * PI * mf / sr).cos();
            let c2 = -pole_r * pole_r;
            // c1^2 ~ 4 and 4*c2 ~ -4, so in f32 this subtraction is a total
            // cancellation right where it matters. In f64 it is exact: c1 and
            // c2 carry 24 bits, so every term fits with room to spare.
            let disc = (c1 as f64) * (c1 as f64) + 4.0 * (c2 as f64);
            if disc >= 0.0 {
                // Repeated or real poles: the impulse response would be n*r^n,
                // not r^n*sin(n*w). See MIN_MODE_FREQ_RATIO, which keeps us well
                // clear of this; the check is what makes the amplitude bound
                // below a proof rather than an observation.
                continue;
            }
            // Poles are (c1 +- i*sqrt(-disc))/2, so sqrt(-disc)/2 = r*sin(w),
            // with `w` the angle the recursion actually runs at rather than the
            // one we asked for.
            let sin_eff = ((-disc).sqrt() as f32) * 0.5 / pole_r;
            self.modes[n].set(f, t60, sr);
            self.amp[n] = a;
            self.sinw[n] = sin_eff.max(1e-5);
            // The mode's own description, for `set_bend` to re-derive from.
            self.base_f[n] = f;
            self.t60[n] = t60;
            amp_sum += a;
            n += 1;
        }
        self.n_modes = n;
        if n == 0 || amp_sum <= 1e-6 {
            self.active = false;
            return;
        }

        // Normalising by the sum of amplitudes bounds the worst case (every
        // partial momentarily in phase) at `gain`, keeping the voice well
        // inside [-1.5, 1.5] before the final soft clip.
        let level = spec.gain * (0.25 + 0.75 * vel) * (1.0 + rng.bipolar() * 0.06) / amp_sum;
        for i in 0..n {
            // Mode::strike sets y[-1]=E, y[-2]=0, so the mode runs
            // y[k] = E * r^(k+1) * sin((k+2)w) / sin(w) and peaks at E/sin(w).
            // `sinw` is the sine of the pole angle the recursion *actually* has
            // (see the discriminant above), not of the requested frequency, so
            // the peak equals `a` even where the two have drifted apart.
            self.modes[i].strike(self.amp[i] * level * self.sinw[i]);
        }

        self.n_body = spec.body.len().min(MAX_BODY);
        for (i, &(freq, q, db)) in spec.body.iter().take(MAX_BODY).enumerate() {
            self.body[i].peaking(freq.min(nyq), q, db, sr);
        }

        self.noise_bp
            .bandpass(spec.noise_freq.min(nyq), spec.noise_q, sr);
        self.noise_coeff = (-6.9078 / (spec.noise_t60.max(0.001) * sr)).exp();
        self.noise_env = 1.0;
        self.noise_gain = spec.noise_amp
            * p.mallet_noise.clamp(0.0, 2.0)
            * (0.35 + 0.65 * hardness)
            * (0.2 + 0.8 * vel)
            * spec.gain;

        self.damper = spec.damper;
        // ⚠ **Struck unbent, always.** The caller re-applies the live wheel on
        // the first sample (see `Voice::render`), so the bend is expressed in
        // exactly one place rather than half here and half there.
        self.bend = 1.0;
        self.rng = Rng::new(rng.next_u64());
        self.trem_phase = rng.next_f32();
        self.trem_inc = 0.0;
        self.active = true;
    }

    /// Stop, whatever the instrument is — the panic path.
    ///
    /// ⛔⛔ **THIS EXISTS BECAUSE `note_off` CORRECTLY DOES NOTHING ON NINE OF
    /// THE FOURTEEN KINDS.** "The key came up" and "stop now" are different
    /// questions, and answering both with the damper meant an undamped bell
    /// ignored an all-notes-off completely — closing the keyboard, changing
    /// part or a DAW's own panic all left a gong ringing.
    ///
    /// ⚠ **A fast fade, not a cut.** Stopping a ringing mode dead mid-cycle is
    /// a click, and a bank of twenty-four of them is a loud one.
    ///
    /// ⚠ **The same fade for every kind, including the ones that have a
    /// damper of their own.** A first cut used the instrument's damper where
    /// it had one, on the reasoning that that is what stopping it sounds like
    /// — and a tubular bell's damper is 3 s, so a panic left it audible for a
    /// second and a half. A panic is not a pedal; it means *now*.
    pub fn silence(&mut self) {
        if !self.active {
            return;
        }
        /// Short enough to read as "stopped", long enough not to click.
        const PANIC_T60: f32 = 0.12;
        let panic = (-6.9078 / (PANIC_T60 * self.sample_rate)).exp();
        // ⛔⛔ **A PANIC AFTER A KEY RELEASE IS THE CASE THE NOTE ABOVE CITES,
        // AND IT WAS THE ONE CASE THIS RETURNED EARLY ON.** The guard read
        // `|| self.releasing`, so once `note_off` had installed the
        // instrument's own damper the panic did nothing at all — play a tubular
        // bell, let the key up, then close the keyboard or change part, and the
        // bank rang on for its full 3 s damper. That is exactly the "a panic is
        // not a pedal; it means *now*" this function was written for, reached
        // from the one direction it did not cover.
        //
        // ⚠ **It may only ever shorten.** A smaller coefficient is a faster
        // fade, so a release already quicker than the panic is left alone —
        // otherwise a panic arriving during a fast fade would *extend* it.
        if self.releasing && self.rel_coeff <= panic {
            return;
        }
        // ⚠ **`rel_gain` is only reset for a voice that was still ringing.**
        // Setting it to 1.0 on a note already fading would jump it back to full
        // volume, which is the click this whole fade exists to avoid.
        if !self.releasing {
            self.rel_gain = 1.0;
        }
        self.releasing = true;
        self.rel_coeff = panic;
    }

    /// Retune the whole bank to `ratio` x its struck pitch, **while it rings**.
    ///
    /// ⛔⛔ **A MODELLED VOICE COULD NOT BE BENT AT ALL BEFORE THIS.**
    /// `Voice::render` computed `current_note + ctx.pitch_bend` and then handed
    /// the modelled branch nothing — `model.render()` takes no pitch — so the
    /// wheel moved the two wavetable oscillators and left every bell, string,
    /// horn and piano exactly where it found them. Twelve of the thirteen
    /// engines, silent on a control the product draws.
    ///
    /// ⚠ **Click-free, because `Mode::set` writes only `c1`/`c2`.** `y1` and
    /// `y2` are the ringing state and they are left alone, so a retuned mode
    /// continues from where it was rather than restarting — which is what a
    /// real bent note does and is why this can be called mid-ring at all.
    ///
    /// ⚠ **The body resonances deliberately do NOT move.** A kalimba's box and
    /// a timpano's kettle are fixed frequencies; bending the note and dragging
    /// the body with it is the classic sampler artefact this engine's whole
    /// docstring is about avoiding.
    ///
    /// ⚠ **Guarded on `ratio == self.bend`**, so an unbent voice never touches
    /// a coefficient. That is what keeps the offline render bit-identical, and
    /// `pack.rs` gates 2.7 million presets on exactly that.
    pub fn set_bend(&mut self, ratio: f32) {
        if !ratio.is_finite() || ratio <= 0.0 || ratio == self.bend {
            return;
        }
        let was = self.bend;
        self.bend = ratio;
        for i in 0..self.n_modes {
            // ⛔ **Level corrected with the pitch — see `Mode::bend`.** A ringing
            // mode's envelope goes as `1 / sin(w)`, so retuning it alone makes a
            // bend a volume control as well as a pitch one.
            self.modes[i].bend(self.base_f[i], self.t60[i], was, ratio, self.sample_rate);
        }
    }

    /// Engage the instrument's damper, if it has one.
    ///
    /// ⛔ **A key coming up is not a request to stop.** Nine of the fourteen
    /// kinds have no damper at all (see [`KindSpec::damper`]) and this is a
    /// no-op for them — a tower bell keeps sounding when you let go of the
    /// rope, and the voice retires on `render`'s own peak follower rather than
    /// on a release.
    ///
    /// ⛔⛔ **A PANIC IS A DIFFERENT QUESTION AND MUST USE [`Self::silence`].**
    /// Routing an all-notes-off through here left a gong sounding at full
    /// level for its whole natural decay with nothing on screen able to stop
    /// it: `is_active()` stays true while the bank rings, and `Voice::render`
    /// holds `env_gain` at unity for exactly that long, so the amp envelope's
    /// release cannot take it away either.
    pub fn note_off(&mut self) {
        // ⛔ **An instrument with no damper ignores this entirely.** See
        // `KindSpec::damper`: a tower bell, a gong, a glockenspiel bar and a
        // kalimba tine are not stopped by letting go of anything, and the
        // voice retires on its own peak follower rather than on a release.
        let Some(t60) = self.damper else {
            return;
        };
        if self.releasing || !self.active {
            return;
        }
        self.releasing = true;
        self.rel_gain = 1.0;
        self.rel_coeff = (-6.9078 / (t60.max(0.01) * self.sample_rate)).exp();
    }

    #[inline]
    pub fn render(&mut self, p: &ModalParams) -> f32 {
        if !self.active {
            return 0.0;
        }

        let mut x = 0.0f32;
        for i in 0..self.n_modes {
            x += self.modes[i].process();
        }

        // Mallet impact: a short filtered noise burst. Without it the attack is
        // a pure sum of sines and reads as synthetic.
        if self.noise_env > 1e-4 {
            x += self.noise_bp.process(self.rng.bipolar()) * self.noise_env * self.noise_gain;
            self.noise_env *= self.noise_coeff;
        }

        for i in 0..self.n_body {
            x = self.body[i].process(x);
        }

        if self.releasing {
            self.rel_gain *= self.rel_coeff;
            x *= self.rel_gain;
        }

        // Activity tracking on the pre-level signal, so a muted voice still
        // retires on its own schedule.
        let a = x.abs();
        self.env *= self.env_coeff;
        if a > self.env {
            self.env = a;
        }
        self.age = self.age.saturating_add(1);
        if self.age > 128 && self.env < SILENCE {
            self.reset();
            return 0.0;
        }

        // Retire modes that have decayed out of relevance. The CPU saving is
        // incidental; the point is that a mode left running slides into the f32
        // subnormal range and *parks there* for the rest of the note, and
        // subnormal arithmetic on a machine without flush-to-zero costs one to
        // two orders of magnitude per operation — a stall, on the audio thread,
        // multiplied by every voice. Measured before this: xylophone spent 0.72
        // mode-seconds of a 3.0 s note subnormal, music box 0.53, marimba 0.35,
        // kalimba 0.31, vibraphone 0.08. MODE_FLOOR is ~ -240 dB, i.e. 164 dB
        // below the level at which the whole voice retires, so nothing that
        // could ever be heard is being discarded. Checked every 256 samples:
        // the fastest mode this module allows (T60 20 ms at 8 kHz) loses at
        // most ~96 dB between checks, which still lands 21 orders of magnitude
        // clear of subnormal.
        const MODE_FLOOR: f32 = 1e-12;
        if self.age & 0xFF == 0 {
            let mut i = 0;
            while i < self.n_modes {
                if self.modes[i].energy() < MODE_FLOOR {
                    self.n_modes -= 1;
                    self.modes.swap(i, self.n_modes);
                    // ⚠ **The description swaps with the mode.** Leaving these
                    // behind would have `set_bend` retune the surviving mode to
                    // the dead one's frequency the next time the wheel moved.
                    self.base_f.swap(i, self.n_modes);
                    self.t60.swap(i, self.n_modes);
                    self.modes[self.n_modes].reset();
                } else {
                    i += 1;
                }
            }
        }

        let depth = p.tremolo_depth.clamp(0.0, 1.0);
        if depth > 1e-3 {
            let rate = p.tremolo_rate.clamp(0.05, 20.0);
            self.trem_inc = rate / self.sample_rate;
            self.trem_phase += self.trem_inc;
            if self.trem_phase >= 1.0 {
                self.trem_phase -= 1.0;
            }
            // Unipolar 0..1 tremolo shape from a parabolic sine approximation.
            let lfo = 0.5 - 0.5 * para_sin(self.trem_phase);
            x *= 1.0 - depth * lfo;
        }

        // `f32::clamp` passes NaN straight through, so a NaN arriving from a
        // broken modulation source used to reach the guard below and *retire the
        // voice* — one bad automation frame silencing every modal note until the
        // next strike. Sanitize here so that guard means only what it says: an
        // internal blowup.
        x *= if p.level.is_finite() {
            p.level.clamp(0.0, 2.0)
        } else {
            1.0
        };

        if !x.is_finite() {
            self.reset();
            return 0.0;
        }
        soft_clip(x)
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn reset(&mut self) {
        for m in self.modes.iter_mut() {
            m.reset();
        }
        for b in self.body.iter_mut() {
            b.reset();
        }
        self.noise_bp.reset();
        self.n_modes = 0;
        self.n_body = 0;
        self.bend = 1.0;
        self.noise_env = 0.0;
        self.noise_gain = 0.0;
        self.trem_phase = 0.0;
        self.releasing = false;
        self.rel_gain = 1.0;
        self.rel_coeff = 1.0;
        self.env = 0.0;
        self.age = 0;
        self.active = false;
    }
}

fn sanitize_sr(sr: f32) -> f32 {
    if sr.is_finite() {
        sr.clamp(8000.0, 384_000.0)
    } else {
        48_000.0
    }
}

/// Bhaskara-style parabolic approximation of `sin(2*pi*phase)` for `phase` in
/// [0,1). Max error ~5%, inaudible for an LFO and far cheaper than `sin`.
#[inline]
fn para_sin(phase: f32) -> f32 {
    let x = phase * 2.0 - 1.0;
    -4.0 * x * (1.0 - x.abs())
}

/// Transparent below 0.8, asymptotic to 1.0 above it. Guarantees the voice can
/// never exceed unity no matter how the partials align.
#[inline]
fn soft_clip(x: f32) -> f32 {
    const T: f32 = 0.8;
    let a = x.abs();
    if a <= T {
        x
    } else {
        let e = a - T;
        let y = T + (1.0 - T) * e / (e + (1.0 - T));
        if x < 0.0 {
            -y
        } else {
            y
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::dominant_bin;

    fn render_buf(kind: ModalKind, f0: f32, vel: f32, sr: f32, n: usize) -> Vec<f32> {
        let p = ModalParams::for_kind(kind);
        let mut v = ModalVoice::new(sr);
        let mut rng = Rng::new(kind as u64 * 977 + f0 as u64);
        v.note_on(f0, vel, &p, &mut rng);
        (0..n).map(|_| v.render(&p)).collect()
    }

    #[test]
    fn every_kind_is_audible_and_bounded() {
        let sr = 48_000.0;
        for &kind in ModalKind::ALL {
            for &f0 in &[55.0f32, 220.0, 587.33, 1760.0] {
                let buf = render_buf(kind, f0, 1.0, sr, sr as usize / 2);
                let mut peak = 0.0f32;
                for &s in &buf {
                    assert!(s.is_finite(), "{} @{} produced non-finite", kind.name(), f0);
                    peak = peak.max(s.abs());
                }
                assert!(
                    peak > 0.02,
                    "{} @{} Hz near-silent: peak {}",
                    kind.name(),
                    f0,
                    peak
                );
                assert!(
                    peak <= 1.5,
                    "{} @{} Hz too loud: peak {}",
                    kind.name(),
                    f0,
                    peak
                );
            }
        }
    }

    #[test]
    fn extreme_pitches_and_sample_rates_stay_stable() {
        for &sr in &[44_100.0f32, 96_000.0, 192_000.0] {
            for &kind in ModalKind::ALL {
                for &f0 in &[20.0f32, 8000.0] {
                    let buf = render_buf(kind, f0, 1.0, sr, 8192);
                    for &s in &buf {
                        assert!(
                            s.is_finite() && s.abs() <= 1.5,
                            "{} @{} Hz sr {} unstable: {}",
                            kind.name(),
                            f0,
                            sr,
                            s
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn goes_inactive_after_note_off() {
        let sr = 48_000.0;
        for &kind in ModalKind::ALL {
            let p = ModalParams::for_kind(kind);
            let mut v = ModalVoice::new(sr);
            let mut rng = Rng::new(7);
            v.note_on(220.0, 1.0, &p, &mut rng);
            for _ in 0..(sr as usize / 4) {
                v.render(&p);
            }
            assert!(v.is_active(), "{} died before note_off", kind.name());
            v.note_off();
            // ⛔⛔ **BUDGETED FROM THE INSTRUMENT'S OWN RING, NOT A FLAT TEN
            // SECONDS — AND THE FLAT ONE WAS ENCODING A BUG.** This asserted
            // that every kind retires within 10 s of note_off, which a gong
            // specified at `base_t60: 10.0` can only do if something is cutting
            // it short. Something was: nine undamped kinds were being dampened
            // anyway, so a tower bell tuned for nine seconds went quiet in 3.2.
            // Fixing that made this test fail, which is the test doing its job
            // in reverse — it had been passing *because* of the defect.
            //
            // ⚠ **2.5x + 3 s covers the SLOWEST mode, not the fundamental.** A
            // church bell's hum carries `dmul` 1.7, so its real T60 is 15.3 s
            // and reaching `SILENCE` (-76 dB) takes about 19. What the test is
            // for is that a voice cannot ring *forever* and leak polyphony;
            // `engines_release_their_voices` holds the harder 30 s line over
            // the whole voice path.
            let limit = (sr * (kind_spec(kind).base_t60 * 2.5 + 3.0)) as usize;
            let mut i = 0;
            while v.is_active() && i < limit {
                v.render(&p);
                i += 1;
            }
            assert!(
                !v.is_active(),
                "{} still active {:.1}s after note_off",
                kind.name(),
                i as f32 / sr
            );
        }
    }

    /// ⛔⛔ **WHICH INSTRUMENTS HAVE A DAMPER, STATED ONCE AND CHECKED BOTH
    /// WAYS.**
    ///
    /// Mike, 2026-09-10: *"ensuring that the bells sounded ultra-realistic for
    /// all genres, not like a toy buzzing."* A church bell rang 3.24 s where
    /// its mode bank is tuned for nine, because `note_off` engaged a damper it
    /// does not have.
    ///
    /// ⚠ **One table over ALL fourteen kinds, not two hand-kept lists.** The
    /// first cut of this gate was two tests over two lists that between them
    /// covered ten — and the four they missed (music box, marimba, xylophone,
    /// kalimba) were four more of the same defect. A single exhaustive table
    /// cannot leave a kind unclassified, and `ModalKind::ALL` below makes
    /// forgetting one a failure rather than a silence.
    #[test]
    fn every_kind_is_damped_or_not_on_purpose() {
        /// `true` where a player can physically stop the sound by releasing:
        /// a vibraphone pedal, a celesta damper, a hand on a timpano, a
        /// handbell against a chest, an orchestral chime's damper bar.
        /// Everything else rings until it stops.
        const DAMPED: &[(ModalKind, bool)] = &[
            (ModalKind::ChurchBell, false),
            (ModalKind::TubularBell, true),
            (ModalKind::HandBell, true),
            (ModalKind::Glockenspiel, false),
            (ModalKind::Celesta, true),
            (ModalKind::MusicBox, false),
            (ModalKind::Marimba, false),
            (ModalKind::Xylophone, false),
            (ModalKind::Vibraphone, true),
            (ModalKind::Kalimba, false),
            (ModalKind::Steelpan, false),
            (ModalKind::Gong, false),
            (ModalKind::Handpan, false),
            (ModalKind::Timpani, true),
        ];

        assert_eq!(
            DAMPED.len(),
            ModalKind::ALL.len(),
            "a ModalKind was added without saying whether it has a damper"
        );
        for &kind in ModalKind::ALL {
            let want = DAMPED
                .iter()
                .find(|(k, _)| *k == kind)
                .unwrap_or_else(|| panic!("{} is not in the damper table", kind.name()))
                .1;
            let spec = kind_spec(kind);
            assert_eq!(
                spec.damper.is_some(),
                want,
                "{}: the table says it {} a damper, its spec says it {}",
                kind.name(),
                if want { "has" } else { "does not have" },
                if spec.damper.is_some() {
                    "does"
                } else {
                    "does not"
                }
            );
            // ⚠ **And a damper has to actually shorten the sound**, or it is
            // one in name only — which is how the church bell's five seconds
            // looked before anybody measured it.
            if let Some(t60) = spec.damper {
                assert!(
                    t60 < spec.base_t60,
                    "{} has a damper that is slower than its own ring                      ({t60:.2}s against {:.2}s), so releasing the key does                      nothing a listener could hear",
                    kind.name(),
                    spec.base_t60
                );
            }
        }
    }

    /// ⛔⛔ **A PANIC MUST STILL BITE AFTER THE KEY HAS COME UP**, which is the
    /// one case `silence` used to return early on. Its own docstring names it:
    /// a tubular bell's damper is 3 s, so a panic arriving during that release
    /// left the bank audible for a second and a half. The existing test above
    /// panics a *fresh* voice, so it could not see this.
    #[test]
    fn a_panic_after_a_key_release_still_stops_it() {
        let sr = 48_000.0;
        for &kind in ModalKind::ALL {
            let spec = kind_spec(kind);
            // Only the damped kinds install a release on `note_off`, which is
            // the state this is about.
            let Some(damper) = spec.damper else { continue };
            if damper < 0.5 {
                continue;
            }
            let p = ModalParams::for_kind(kind);

            let level = |v: &mut ModalVoice, secs: f32| -> f32 {
                for _ in 0..((secs * sr) as usize) {
                    v.render(&p);
                }
                let mut peak = 0.0f32;
                for _ in 0..2048 {
                    peak = peak.max(v.render(&p).abs());
                }
                peak
            };

            // Released, then panicked a moment later.
            let mut panicked = ModalVoice::new(sr);
            let mut rng = Rng::new(11);
            panicked.note_on(220.0, 1.0, &p, &mut rng);
            for _ in 0..(sr as usize / 4) {
                panicked.render(&p);
            }
            panicked.note_off();
            for _ in 0..(sr as usize / 100) {
                panicked.render(&p);
            }
            panicked.silence();

            // The same voice, released and left to its own damper.
            let mut damped = ModalVoice::new(sr);
            let mut rng2 = Rng::new(11);
            damped.note_on(220.0, 1.0, &p, &mut rng2);
            for _ in 0..(sr as usize / 4) {
                damped.render(&p);
            }
            damped.note_off();
            for _ in 0..(sr as usize / 100) {
                damped.render(&p);
            }

            // A third of a second later the panicked one must be far quieter.
            let after_panic = level(&mut panicked, 0.33);
            let after_damper = level(&mut damped, 0.33);
            assert!(
                after_panic < after_damper * 0.5 || after_panic < 1.0e-4,
                "{kind:?}: a panic after the key came up left {after_panic}                  against the damper's {after_damper}"
            );
        }
    }

    /// ⛔⛔ **"THE KEY CAME UP" AND "STOP NOW" ARE DIFFERENT QUESTIONS.**
    ///
    /// An undamped kind must ignore the first and obey the second. Answering
    /// both with the damper is what left a gong ringing through an
    /// all-notes-off; answering neither would put the damper back on a tower
    /// bell. Both halves are asserted, over every kind.
    #[test]
    fn a_key_release_is_not_a_panic() {
        let sr = 48_000.0;
        /// Level after `secs` of rendering, as a fraction of the level while
        /// the note was sounding.
        fn ran(v: &mut ModalVoice, p: &ModalParams, secs: f32, sr: f32) -> f32 {
            let mut loud = 0.0f32;
            for _ in 0..(sr as usize / 4) {
                loud = loud.max(v.render(p).abs());
            }
            let mut after = 0.0f32;
            for _ in 0..((secs * sr) as usize) {
                v.render(p);
            }
            for _ in 0..2048 {
                after = after.max(v.render(p).abs());
            }
            if loud <= 1.0e-6 {
                0.0
            } else {
                after / loud
            }
        }

        for &kind in ModalKind::ALL {
            let p = ModalParams::for_kind(kind);
            let spec = kind_spec(kind);

            // 1. A key release. An undamped kind must be barely affected.
            let mut v = ModalVoice::new(sr);
            let mut rng = Rng::new(7);
            v.note_on(220.0, 1.0, &p, &mut rng);
            let mut released = ModalVoice::new(sr);
            let mut rng2 = Rng::new(7);
            released.note_on(220.0, 1.0, &p, &mut rng2);
            released.note_off();
            let free = ran(&mut v, &p, 0.4, sr);
            let after_key = ran(&mut released, &p, 0.4, sr);
            if spec.damper.is_none() && free > 0.02 {
                assert!(
                    after_key > free * 0.7,
                    "{} has no damper, but letting go took it from {free:.4}                      to {after_key:.4} — a key release is not a stop",
                    kind.name()
                );
            }

            // 2. A panic. EVERY kind must go quiet, damper or not.
            let mut panicked = ModalVoice::new(sr);
            let mut rng3 = Rng::new(7);
            panicked.note_on(220.0, 1.0, &p, &mut rng3);
            panicked.silence();
            let after_panic = ran(&mut panicked, &p, 0.4, sr);
            assert!(
                after_panic < 0.02,
                "{} was still at {after_panic:.4} of its playing level 0.4 s                  after a panic",
                kind.name()
            );
        }
    }

    #[test]
    fn pitched_kinds_land_on_the_right_fundamental() {
        // Kinds whose strongest partial is the played pitch. Church bells, gongs
        // and tubular bells are deliberately excluded: a bell's loudest partial
        // is the nominal (2x), a chime's fundamental is absent by design, and a
        // gong has no pitch at all.
        const PITCHED: &[ModalKind] = &[
            ModalKind::HandBell,
            ModalKind::Glockenspiel,
            ModalKind::Celesta,
            ModalKind::MusicBox,
            ModalKind::Marimba,
            ModalKind::Xylophone,
            ModalKind::Vibraphone,
            ModalKind::Kalimba,
            ModalKind::Steelpan,
            ModalKind::Handpan,
            ModalKind::Timpani,
        ];
        let sr = 44_100.0;
        const N: usize = 8192;
        for &kind in PITCHED {
            for &f0 in &[220.0f32, 440.0] {
                let buf = render_buf(kind, f0, 0.7, sr, N);
                let bin = dominant_bin(&buf) as f32;
                let expect = f0 * N as f32 / sr;
                assert!(
                    (bin - expect).abs() <= 2.0,
                    "{} @{} Hz: dominant bin {}, expected {:.1}",
                    kind.name(),
                    f0,
                    bin,
                    expect
                );
            }
        }
    }

    #[test]
    fn retrigger_does_not_carry_over_or_blow_up() {
        let sr = 48_000.0;
        for &kind in ModalKind::ALL {
            let p = ModalParams::for_kind(kind);
            let mut v = ModalVoice::new(sr);
            let mut rng = Rng::new(3);
            for _ in 0..8 {
                v.note_on(330.0, 1.0, &p, &mut rng);
                for _ in 0..2000 {
                    let s = v.render(&p);
                    assert!(s.is_finite() && s.abs() <= 1.5, "{} retrigger", kind.name());
                }
            }
            // A fresh strike after a reset must still be audible.
            v.reset();
            v.note_on(330.0, 1.0, &p, &mut rng);
            let peak = (0..4000).fold(0.0f32, |m, _| m.max(v.render(&p).abs()));
            assert!(peak > 0.02, "{} silent after reset", kind.name());
        }
    }

    #[test]
    fn parameter_extremes_are_safe() {
        let sr = 48_000.0;
        for &kind in ModalKind::ALL {
            for &(decay, bright, inh, damp, lvl) in &[
                (0.0f32, 0.0f32, -1.0f32, 0.0f32, 0.0f32),
                (100.0, 1.0, 1.0, 1.0, 2.0),
                (f32::NAN, f32::NAN, f32::NAN, f32::NAN, f32::NAN),
            ] {
                let p = ModalParams {
                    kind,
                    decay,
                    brightness: bright,
                    inharmonicity: inh,
                    damping: damp,
                    mallet_noise: 1.0,
                    tremolo_rate: 5.5,
                    tremolo_depth: 0.6,
                    level: lvl,
                };
                let mut v = ModalVoice::new(sr);
                let mut rng = Rng::new(11);
                v.note_on(440.0, 1.0, &p, &mut rng);
                for _ in 0..4096 {
                    let s = v.render(&p);
                    assert!(
                        s.is_finite() && s.abs() <= 1.5,
                        "{} extremes: {}",
                        kind.name(),
                        s
                    );
                }
            }
        }
    }

    #[test]
    fn marimba_and_xylophone_differ_in_their_first_overtone() {
        // The 4x vs 3x overtone is the defining difference; assert the tables
        // actually encode it so a future edit cannot silently merge them.
        assert!((MARIMBA[1].0 - 4.0).abs() < 0.05);
        assert!((XYLOPHONE[1].0 - 3.0).abs() < 0.05);
        assert!((CHURCH_BELL[2].0 - 1.2).abs() < 0.01, "bell tierce");
    }

    /// Hann-windowed magnitude at a given frequency. A rectangular window leaks
    /// so badly on these fast-decaying signals that broadband measures are
    /// meaningless; windowing is required to read individual partials.
    fn partial_mag(seg: &[f32], freq: f32, sr: f32) -> f32 {
        let n = seg.len();
        let w: Vec<f32> = seg
            .iter()
            .enumerate()
            .map(|(i, &x)| x * (0.5 - 0.5 * (2.0 * PI * i as f32 / n as f32).cos()))
            .collect();
        let m = crate::fft::magnitude_spectrum(&w);
        m[((freq * n as f32 / sr).round() as usize).min(m.len() - 1)]
    }

    #[test]
    fn harder_strikes_are_brighter_not_just_louder() {
        // The complaint that started this module: velocity that only changes
        // level sounds synthetic. A hard mallet must couple more energy into the
        // high modes, so the overtone-to-fundamental ratio must actually rise.
        let sr = 48_000.0;
        let f0 = 261.63;
        for &(kind, overtone) in &[
            (ModalKind::Marimba, 3.99),
            (ModalKind::Vibraphone, 3.99),
            (ModalKind::Xylophone, 2.99),
            (ModalKind::Glockenspiel, 2.756),
            // Not the bell's nominal (2.0): that is a *tuned* principal partial
            // and is loud at any velocity. A hard clapper shows up in the upper
            // partials, which is where a bell's "splash" comes from.
            (ModalKind::ChurchBell, 4.2),
        ] {
            let ratio = |vel: f32| {
                let b = render_buf(kind, f0, vel, sr, 8192);
                partial_mag(&b, f0 * overtone, sr) / partial_mag(&b, f0, sr).max(1e-12)
            };
            let (soft, hard) = (ratio(0.15), ratio(1.0));
            assert!(
                hard > soft * 1.3,
                "{}: overtone/fundamental barely moved with velocity ({:.4} -> {:.4})",
                kind.name(),
                soft,
                hard
            );
        }
    }

    #[test]
    fn high_partials_decay_faster_than_the_fundamental() {
        // Universal for struck objects, and what makes the attack bright and the
        // tail pure. Compare the overtone ratio at the attack against the tail.
        let sr = 48_000.0;
        let f0 = 261.63;
        for &(kind, overtone) in &[
            (ModalKind::Marimba, 3.99),
            (ModalKind::Vibraphone, 3.99),
            (ModalKind::Handpan, 3.0),
            (ModalKind::Steelpan, 3.0),
            (ModalKind::ChurchBell, 3.0),
        ] {
            let b = render_buf(kind, f0, 1.0, sr, 32768);
            let at = |seg: &[f32]| {
                partial_mag(seg, f0 * overtone, sr) / partial_mag(seg, f0, sr).max(1e-12)
            };
            let (attack, tail) = (at(&b[..8192]), at(&b[16384..]));
            assert!(
                tail < attack * 0.8,
                "{}: tail is not purer than the attack ({:.4} -> {:.4})",
                kind.name(),
                attack,
                tail
            );
        }
    }

    #[test]
    fn repeated_strikes_are_not_identical() {
        // Per-note detune and amplitude jitter: without this a fast roll sounds
        // like a machine gun.
        let sr = 48_000.0;
        let p = ModalParams::for_kind(ModalKind::Marimba);
        let mut rng = Rng::new(42);
        let mut prev: Option<Vec<f32>> = None;
        for _ in 0..4 {
            let mut v = ModalVoice::new(sr);
            v.note_on(261.63, 0.8, &p, &mut rng);
            let buf: Vec<f32> = (0..4096).map(|_| v.render(&p)).collect();
            if let Some(prev) = &prev {
                let diff: f32 = buf
                    .iter()
                    .zip(prev)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0f32, f32::max);
                assert!(diff > 1e-3, "consecutive strikes were identical");
            }
            prev = Some(buf);
        }
    }

    #[test]
    fn tremolo_modulates_the_vibraphone() {
        let sr = 48_000.0;
        let mut p = ModalParams::for_kind(ModalKind::Vibraphone);
        assert!(p.tremolo_depth > 0.0, "vibraphone motor should default on");
        p.tremolo_rate = 6.0;
        p.tremolo_depth = 0.9;
        let mut v = ModalVoice::new(sr);
        let mut rng = Rng::new(5);
        v.note_on(261.63, 1.0, &p, &mut rng);
        // Envelope over one tremolo cycle should show a clear peak and trough.
        let buf: Vec<f32> = (0..(sr as usize / 2)).map(|_| v.render(&p)).collect();
        let win = sr as usize / 100;
        let mut lo = f32::MAX;
        let mut hi = 0.0f32;
        for c in buf[win..].chunks(win) {
            let pk = c.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
            lo = lo.min(pk);
            hi = hi.max(pk);
        }
        assert!(hi > lo * 2.0, "tremolo too shallow: {:.4}..{:.4}", lo, hi);
    }

    #[test]
    fn no_mode_ever_parks_on_a_subnormal() {
        // Regression: an exhausted mode used to keep recursing all the way down
        // into the f32 subnormal range and sit there for the rest of the note.
        // Subnormal arithmetic without flush-to-zero is one to two orders of
        // magnitude slower per operation, so this is a CPU stall on the audio
        // thread, once per voice, every note. Xylophone was the worst: 0.72
        // mode-seconds subnormal out of a 3.0 s note.
        let sr = 48_000.0f32;
        for &kind in ModalKind::ALL {
            let mut p = ModalParams::for_kind(kind);
            p.decay = 4.0;
            let mut v = ModalVoice::new(sr);
            let mut rng = Rng::new(7);
            v.note_on(110.0, 1.0, &p, &mut rng);
            let mut i = 0usize;
            while v.is_active() && i < (sr as usize * 60) {
                v.render(&p);
                for m in 0..v.n_modes {
                    let e = v.modes[m].energy();
                    assert!(
                        e == 0.0 || e >= f32::MIN_POSITIVE,
                        "{} went subnormal ({:e}) at {:.2}s — denormal stall on the audio thread",
                        kind.name(),
                        e,
                        i as f32 / sr
                    );
                }
                i += 1;
            }
        }
    }

    #[test]
    fn low_partials_never_blow_up_at_any_supported_sample_rate() {
        // Regression, and the nastiest defect this module had. `Mode` builds its
        // recursion from cos(w); below w ~ 3e-4 rad/sample the f32 rounding of
        // cos swamps the 1 - cos(w) = w^2/2 term, the conjugate pole pair
        // degenerates, and the impulse response grows like n*r^n. Measured then:
        // church bell at 20 Hz / 320 kHz peaked 207x over target, gong 200x,
        // 143x at 288 kHz — seconds of full-scale saturated buzz. The old guard
        // was an absolute 5 Hz floor, which is blind to the sample rate.
        //
        // `level` is applied after the body filter and before the soft clip, so
        // a tiny level lets us read the true pre-clip peak.
        const PROBE: f32 = 0.002;
        for &sr in &[
            8_000.0f32, 22_050.0, 44_100.0, 48_000.0, 88_200.0, 96_000.0, 176_400.0, 192_000.0,
            240_000.0, 256_000.0, 288_000.0, 320_000.0, 352_800.0, 384_000.0,
        ] {
            for &kind in ModalKind::ALL {
                for &inh in &[-1.0f32, 0.0, 1.0] {
                    for &f0 in &[20.0f32, 21.0, 23.0, 25.0, 27.5, 30.0, 41.2] {
                        let mut p = ModalParams::for_kind(kind);
                        p.inharmonicity = inh;
                        p.decay = 4.0;
                        p.level = PROBE;
                        let mut v = ModalVoice::new(sr);
                        let mut rng = Rng::new(99);
                        v.note_on(f0, 1.0, &p, &mut rng);
                        let mut pk = 0.0f32;
                        for _ in 0..(sr as usize * 3) {
                            pk = pk.max(v.render(&p).abs());
                        }
                        let raw = pk / PROBE;
                        assert!(
                            raw <= 1.5,
                            "{} f0 {} sr {} inh {}: pre-clip peak {:.1}x (bank is normalised to ~1.0)",
                            kind.name(),
                            f0,
                            sr,
                            inh,
                            raw
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn nan_level_mutes_but_does_not_kill_the_voice() {
        // `f32::clamp` propagates NaN, so a NaN level used to reach the
        // non-finite guard in render() and retire the voice outright — one bad
        // automation frame silencing the note until the next strike.
        let sr = 48_000.0f32;
        let mut p = ModalParams::for_kind(ModalKind::Vibraphone);
        let mut v = ModalVoice::new(sr);
        let mut rng = Rng::new(21);
        v.note_on(261.63, 1.0, &p, &mut rng);
        p.level = f32::NAN;
        for _ in 0..4800 {
            let s = v.render(&p);
            assert!(s.is_finite() && s.abs() <= 1.0);
        }
        assert!(v.is_active(), "NaN level killed the voice");
        // Recovering the parameter must recover the sound.
        p.level = 1.0;
        let pk = (0..4800).fold(0.0f32, |m, _| m.max(v.render(&p).abs()));
        assert!(pk > 0.02, "voice did not come back after level recovered");
    }

    #[test]
    fn all_kinds_are_named_and_listed() {
        assert_eq!(ModalKind::ALL.len(), 14);
        for &k in ModalKind::ALL {
            assert!(!k.name().is_empty());
        }
    }
}
