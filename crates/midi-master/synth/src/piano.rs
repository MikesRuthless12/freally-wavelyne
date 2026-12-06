//! Struck- and plucked-string keyboard instruments: acoustic pianos, electric
//! pianos, clavinet, harpsichord, celeste and toy piano.
//!
//! # Why a modal bank
//!
//! The defining acoustic feature of a piano is **inharmonicity**. A real piano
//! string is a stiff bar as much as it is an ideal string, so its partials are
//! stretched sharp of the pure harmonic series:
//!
//! ```text
//!     f_n = n * f0 * sqrt(1 + B * n^2)
//! ```
//!
//! `B` is the inharmonicity coefficient (Young, *Inharmonicity of Plain Wire
//! Piano Strings*, JASA 1952). It is around 1e-5 for the long wound bass
//! strings, ~1e-4 through the middle of a concert grand, and rises past 1e-3 in
//! the short treble — which is exactly why tuners stretch-tune octaves. Without
//! this stretch you get "generic struck tone", not piano.
//!
//! A modal bank makes that formula trivially expressible and is *provably*
//! stable: every partial is an independent two-pole resonator with pole radius
//! strictly inside the unit circle, there is no feedback path anywhere in the
//! voice, and the output passes a bounded saturator. A waveguide with an
//! allpass dispersion filter would be cheaper for the bass but far harder to
//! prove stable across 20 Hz..8 kHz and 44.1k..192k, so modal it is.
//!
//! # The rest of the physics that matters
//!
//! * **Unison strings.** Mid and treble notes have 2-3 strings tuned within a
//!   couple of cents. In-phase motion couples strongly to the bridge and dies
//!   fast; out-of-phase motion does not, and rings on. That is the piano's
//!   characteristic *double decay* plus the slow shimmer. It is modelled by
//!   giving each copy its own T60 (x0.40 for the prompt sound, x1.0 for the
//!   aftersound) and its own launch amplitude (0 dB / -3 dB): the prompt sound
//!   dominates the first moment, then dies away and leaves the aftersound
//!   alone, which is what puts the knee in the envelope. Single bass strings
//!   show the same thing via their two polarisations, so we always model at
//!   least two copies.
//!
//! # Known limitation
//!
//! `resonator::Mode` stores its recursion coefficient `c1 = 2 r cos(w)` in f32.
//! When `w` is very small that quantises the pole *angle* badly: at 192 kHz a
//! 27.5 Hz partial lands about 30 cents sharp (at 44.1/48 kHz the same partial
//! is inside 1 cent, and 96 kHz is inside 8 cents). Fixing it means holding the
//! coefficients in f64, or moving `Mode` to a coupled/state-variable form that
//! stays well conditioned as `w -> 0`; it cannot be worked around from here,
//! and it affects every modal voice in this crate, not just this one.
//! * **Strike point.** The hammer hits ~1/8 of the way along the string, which
//!   notches out the 8th partial: `A_n ∝ sin(n·pi·alpha)/n^s`.
//! * **Hammer hardness.** A soft blow excites a handful of partials, a hard one
//!   excites dozens. Modelled as a knee that moves *steeply* with velocity, so
//!   dynamics change timbre and not merely level.
//! * **Per-partial decay.** High partials radiate and lose energy far faster:
//!   `T60_n = T60_1 * ratio^-d`.
//! * **Soundboard.** Fixed body resonances that do not track the played pitch.
//! * **Pickup nonlinearity.** Rhodes/Wurlitzer/Clavinet pickups are asymmetric
//!   and amplitude-dependent — the source of the Rhodes "bark" that fades as
//!   the note decays.

use crate::resonator::{Biquad, BodyFilter, BodyPeak, Mode};
use crate::rng::Rng;
use core::f32::consts::{PI, TAU};

/// Upper bound on the classic voice's resonators (partials x unison strings).
///
/// ⚠ **Kept at 96 for the classic voice on purpose**: it is part of what that
/// voice sounds like, and Pale Hymnal plays it.
const CLASSIC_MAX_MODES: usize = 96;

/// Upper bound on resonators per voice. The acoustic voice needs more than the
/// classic one: a bass string carries audible partials to 3 kHz, which at
/// 27.5 Hz is over eighty of them.
const MAX_MODES: usize = 160;

/// Soundboard and case resonances the hammer blow excites (the knock).
const MAX_KNOCK: usize = 20;

/// Reference pitch for the register-dependent constants: C4, 261.63 Hz.
const F_REF: f32 = 261.6256;

/// The keyboard instruments this module covers.
#[derive(Copy, Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum PianoKind {
    GrandPiano,
    UprightPiano,
    HonkyTonk,
    RhodesEP,
    WurlitzerEP,
    Clavinet,
    Harpsichord,
    Celeste,
    ToyPiano,
}

impl PianoKind {
    /// Every variant, in a stable order (used to index the pre-built bodies).
    pub const ALL: &'static [PianoKind] = &[
        PianoKind::GrandPiano,
        PianoKind::UprightPiano,
        PianoKind::HonkyTonk,
        PianoKind::RhodesEP,
        PianoKind::WurlitzerEP,
        PianoKind::Clavinet,
        PianoKind::Harpsichord,
        PianoKind::Celeste,
        PianoKind::ToyPiano,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            PianoKind::GrandPiano => "Grand Piano",
            PianoKind::UprightPiano => "Upright Piano",
            PianoKind::HonkyTonk => "Honky Tonk",
            PianoKind::RhodesEP => "Tine Electric Piano",
            PianoKind::WurlitzerEP => "Reed Electric Piano",
            PianoKind::Clavinet => "Clav",
            PianoKind::Harpsichord => "Harpsichord",
            PianoKind::Celeste => "Celeste",
            PianoKind::ToyPiano => "Toy Piano",
        }
    }

    fn index(self) -> usize {
        match self {
            PianoKind::GrandPiano => 0,
            PianoKind::UprightPiano => 1,
            PianoKind::HonkyTonk => 2,
            PianoKind::RhodesEP => 3,
            PianoKind::WurlitzerEP => 4,
            PianoKind::Clavinet => 5,
            PianoKind::Harpsichord => 6,
            PianoKind::Celeste => 7,
            PianoKind::ToyPiano => 8,
        }
    }
}

/// Player-facing controls. Everything structural is read at `note_on`; `body`,
/// `level` and `sustain_pedal` are live per-sample.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PianoParams {
    pub kind: PianoKind,
    /// Hammer hardness, 0 = felt-soft, 1 = lacquered-hard. Moves the partial
    /// knee one octave either side of the kind's default (x0.5 .. x2).
    pub hardness: f32,
    /// Multiplier on string decay time (0.1..8).
    pub decay: f32,
    /// Soundboard / pickup resonance mix, 0..1.
    pub body: f32,
    /// Multiplier on unison detune (0 = perfect unison, 1 = the real thing).
    pub detune: f32,
    /// Hammer thump / plectrum click level, 0..2.
    pub hammer_noise: f32,
    /// Multiplier on the modelled inharmonicity B (0 = perfectly harmonic).
    pub inharmonicity: f32,
    /// Multiplier on the kind's damper time (0.05..10).
    pub release: f32,
    /// How fast the **prompt sound** dies, as a multiple of the kind's own
    /// figure. 1.0 is the unison model's baseline; smaller is a sharper knee.
    ///
    /// ⛔⛔ **This exists because the right answer differs by caller** — Mike,
    /// 2026-09-01: *"they start off with a guitar type of sound instead of the
    /// sound you get when you press a key."* A factory piano wants the prompt
    /// sound gone quickly: published measurements of coupled unison strings put the
    /// in-phase motion dying five to ten times faster than the out-of-phase, and
    /// that ratio is what puts the knee where a listener hears a hammer. Baking
    /// it into `note_on` also applied it to `signature.rs`' **Pale Hymnal** and
    /// **Parallax**, both of which are built on a soft-struck grand feeding a
    /// sympathetic bank — shorten the piano under them and they lose what
    /// distinguishes them from each other, which
    /// `kinds_stay_distinct_across_the_parameter_space` caught immediately.
    ///
    /// ⚠ **So the default is the old behaviour** and only the preset library asks
    /// for the sharper knee. A shared voice should not be re-voiced for one of
    /// its callers.
    #[serde(default = "one")]
    pub prompt_decay: f32,
    /// Multiplier on the kind's `partial_damp`, which sets how much faster high
    /// partials die than low ones.
    ///
    /// ⛔⛔ **MEASURED AGAINST REAL PIANOS, NOT CHOSEN.** Mike, 2026-09-01:
    /// *"the pianos were still sounding like a guitar string at the beginning."*
    /// Rendering our grand and a recorded one through the same descriptor
    /// settled what five rounds of listening could not — energy above 2 kHz,
    /// from the strike to 300 ms later:
    ///
    /// | | fall |
    /// |---|---|
    /// | recorded grand, soft | +3.2 dB |
    /// | recorded grand, hard | +5.6 dB |
    /// | recorded upright | +0.5 dB |
    /// | **ours** | **+10.8 dB** |
    /// | **a plucked string, recorded** | **+13.5 dB** |
    /// | **our own guitar** | **+14.9 dB** |
    ///
    /// Our piano was shedding its top end at the rate of a *plucked* string, and
    /// landing within two decibels of our own guitar. A struck piano string is
    /// long, heavy and coupled to a soundboard, so it holds its upper partials;
    /// a plucked one dumps them in a third of a second. That difference is the
    /// whole of what Mike was hearing, and it is one number.
    ///
    /// ⚠ **A parameter and not a change to the spec**, for the same reason
    /// [`PianoParams::prompt_decay`] is: `signature.rs` builds Pale Hymnal and
    /// Parallax on the same kind, and re-voicing the shared instrument to suit
    /// the factory presets is what `kinds_stay_distinct_across_the_parameter_space`
    /// exists to catch.
    #[serde(default = "one")]
    pub damp: f32,
    /// Play the **measured acoustic piano** instead of the classic voice. Only
    /// read for the three hammered kinds — `GrandPiano`, `UprightPiano` and
    /// `HonkyTonk` — and ignored for every other kind.
    ///
    /// ⛔⛔ **WHY IT EXISTS** — Mike, 2026-10-06: *"ensure that my PIANO SOUNDS
    /// REALISTIC instead of a buzzing sound … for my 'Grand Piano' and 'Upright
    /// Piano'"*. The classic voice was measured against a recorded concert
    /// grand and an upright, note by note, and differed in four ways that each
    /// read as buzz: inharmonicity a third of the real figure, a hammer knee
    /// counted in partial numbers (so a treble note at mf carried its 3rd–5th
    /// partials 25–30 dB louder than a real one), no soundboard knock at all,
    /// and an onset that jumps from silence in one sample. See
    /// [`AcousticSpec`] for the measured figures and what each one replaced.
    ///
    /// ⚠ **A flag and not a change to the classic voice**, for the reason
    /// [`Self::prompt_decay`] gives: `signature.rs` builds Pale Hymnal on
    /// `GrandPiano`, and that instrument must sound exactly as it did. The
    /// preset library turns this on for its acoustic pianos; nothing else does.
    #[serde(default)]
    pub acoustic: bool,
    /// Damper pedal: while true, `note_off` does not engage the dampers.
    pub sustain_pedal: bool,
    /// ⛔⛔ **A PIANIST'S PEDAL: A NOTE RINGS OUT UNTIL THE NEXT ONE.** Mike,
    /// 2026-10-12, of a recorded grand that rings for seven seconds: *"it
    /// should play the entire waveform so that way if you only have 1 key
    /// being played for the countermelody or whatever with the 'Grand Piano'
    /// that it plays the whole note out."* A released key leaves its dampers
    /// up, and the next note struck changes the pedal: every note already let
    /// go is damped then, and a key still held keeps ringing. So a lone note
    /// plays its whole decay, and a chord change still clears the last chord.
    ///
    /// ⚠ **Not [`Self::sustain_pedal`]**, which holds the pedal down for ever:
    /// with twelve voices, a fast part would steal notes still ringing at full
    /// level, and a stolen voice is cut, not faded.
    ///
    /// ⚠ Left out of a patch's JSON while it is off, so every patch saved
    /// before it — and every fingerprint taken of one — is unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repedal: bool,
    /// Output level.
    pub level: f32,
}

impl Default for PianoParams {
    fn default() -> Self {
        PianoParams {
            kind: PianoKind::GrandPiano,
            hardness: 0.5,
            decay: 1.0,
            body: 0.85,
            detune: 1.0,
            hammer_noise: 1.0,
            inharmonicity: 1.0,
            release: 1.0,
            prompt_decay: 1.0,
            damp: 1.0,
            acoustic: false,
            sustain_pedal: false,
            repedal: false,
            level: 1.0,
        }
    }
}

/// Serde's default for [`PianoParams::prompt_decay`], so a project saved before
/// the field existed still loads with the behaviour it was saved under.
fn one() -> f32 {
    1.0
}

// ---------------------------------------------------------------------------
// Per-kind physical constants
// ---------------------------------------------------------------------------

#[derive(Copy, Clone, PartialEq, Eq)]
enum Model {
    /// Stiff string: `f_n = n*f0*sqrt(1 + B n^2)`.
    Stiff,
    /// Transversely vibrating free bar (celeste, toy piano).
    Bar,
}

struct Spec {
    model: Model,
    /// Inharmonicity coefficient at C4; scaled by register in `inharmonicity`.
    b_ref: f32,
    n_partials: usize,
    max_strings: usize,
    /// Half-spread of the unison detune, in cents.
    detune_cents: f32,
    /// T60 of the fundamental at C4, seconds.
    t60: f32,
    /// How much faster high notes decay: `T60 *= (F_REF/f0)^t60_slope`.
    t60_slope: f32,
    /// How much faster high partials decay: `T60_n = T60_1 * ratio^-partial_damp`.
    partial_damp: f32,
    /// Spectral slope of the excitation: `A_n ∝ n^-amp_slope`.
    amp_slope: f32,
    /// Partial index of the hammer knee at zero velocity...
    knee_min: f32,
    /// ...and how far velocity pushes it up.
    knee_range: f32,
    /// 0 = knee is velocity-independent (harpsichord), 1 = fully velocity-driven.
    vel_bright: f32,
    /// Output level at velocity 0 (harpsichords are near 1: fixed dynamics).
    vel_floor: f32,
    vel_exp: f32,
    /// Attenuation applied to even partials (Wurlitzer's hollow reed tone).
    odd_bias: f32,
    /// Hammer/plectrum contact point as a fraction of string length.
    strike_pos: f32,
    /// Asymmetric pickup nonlinearity depth.
    pickup: f32,
    noise_level: f32,
    noise_decay: f32,
    noise_freq: f32,
    /// Band-pass the transient (bright tick) instead of low-passing it (thump).
    noise_bp: bool,
    /// T60 of the damper felt at C4.
    damper_t60: f32,
    /// Extra inharmonic partials: (ratio, amplitude, T60 scale).
    extras: &'static [(f32, f32, f32)],
    /// Per-mode amplitudes for `Model::Bar`.
    bar_amps: &'static [f32],
    body: &'static [BodyPeak],
    out_gain: f32,
}

impl Default for Spec {
    fn default() -> Self {
        Spec {
            model: Model::Stiff,
            b_ref: 1.0e-4,
            n_partials: 30,
            max_strings: 3,
            detune_cents: 0.9,
            t60: 8.0,
            t60_slope: 0.8,
            // ⛔ **`T60_n = T60_1 · n^-partial_damp`, and 0.75 is too slow to be a
            // piano.** It put the 10th partial at 8 × 10^-0.75 = **1.4 s**, so in
            // the first tenth of a second the top of the spectrum barely moved and
            // the tone did not evolve at all — a static harmonic stack, which is
            // what a plucked or bowed string sounds like. Measured piano strings
            // lose their upper partials far faster than that; at 1.3 the 10th
            // partial is ~0.4 s and the bright edge of the strike falls away
            // within the attack, which is the "ping, then tone" of a real piano.
            // ⛔⛔ **1.0, NOT 1.3, AND THIS IS WHY THE TONE WAS A SINE** (2026-09-05).
            // `pt60 = t60_0 * ratio^(-partial_damp)`, so 1.3 gave a grand at C4
            // these decays, printed straight out of the builder: partial 10
            // **60 ms**, partial 20 **24 ms**, partial 30 **14 ms**. Every partial
            // above the seventh was gone before the note was 43 ms old, which is
            // why `hf>2kHz` measured 0.005 falling to 0.000 and why 30 ms of a
            // grand held exactly the 15 zero crossings of its own fundamental.
            //
            // ▶ **1.0 is the measured law, not a taste.** The standard acoustics text puts a
            // piano partial's decay rate rising about linearly with partial number,
            // which is T60 proportional to 1/n — an exponent of one. At 1.0 partial
            // 10 rings 0.75 s and partial 20 0.4 s, so the upper harmonics are still
            // there when the ear looks for them.
            partial_damp: 1.0,
            // ⛔⛔ **0.95, NOT 1.25, BECAUSE A GRAND WAS RENDERING AS A SINE**
            // (2026-09-05). `a = comb / n^amp_slope`, so 1.25 put partial 8 at
            // 13% and partial 16 at 5% of the fundamental — and
            // `probe_the_attack` measured the consequence: **0.5% of the energy
            // above 2 kHz** and 15 zero crossings in 30 ms at C4, which is 7.85
            // cycles of the fundamental and nothing else. A real grand at that
            // pitch and velocity carries several percent up there; it is what the
            // hammer's brightness rides on, and without it there is no strike to
            // hear however sharp the envelope is.
            //
            // ⚠ **The knee still shapes velocity** — at 0.85 it sits at partial
            // 21 — so this raises the ceiling the knee works under rather than
            // replacing it. A soft blow is still dull.
            amp_slope: 0.95,
            knee_min: 1.6,
            knee_range: 26.0,
            vel_bright: 1.0,
            vel_floor: 0.04,
            vel_exp: 1.35,
            odd_bias: 0.0,
            strike_pos: 0.125,
            pickup: 0.0,
            // ⚠ **Left at the instrument's own figure, and raised per preset
            // instead.** Lifting it here to 0.24 also lifted it for every consumer
            // of the grand — including `signature.rs`' Pale Hymnal and Parallax,
            // which both build on `PianoKind::GrandPiano` and multiply this by
            // their own `hammer_noise`. More broadband knock is *shared* content,
            // so it pushed the two kinds together and
            // `kinds_stay_distinct_across_the_parameter_space` caught it. A spec
            // is the instrument's physics; how hard it is struck is the preset's
            // business, so `generator.rs` sets `hammer_noise` for the factory
            // pianos and this stays as measured.
            // ⛔⛔ **THE KEY STRIKE, AND IT WAS INAUDIBLE** — Mike, 2026-09-05:
            // *"they don't sound like a key strike, which would be higher pitched
            // for the grand piano."* A 6 ms burst at 0.10 under a modal sum that
            // arrives at 0.63 is 24 dB down and gone before the ear resolves it.
            // 0.30 over 12 ms is a felt hammer on a string: present, then gone.
            //
            // ⚠ **3600 Hz, up from 2200** — his "higher pitched" in as many
            // words. The knock of a grand's action is brighter than an upright's,
            // which is the one place this and `UprightPiano` should differ most.
            noise_level: 0.30,
            noise_decay: 0.012,
            noise_freq: 3600.0,
            noise_bp: false,
            damper_t60: 0.13,
            extras: &[],
            bar_amps: &[],
            body: &GRAND_BODY,
            out_gain: 1.25,
        }
    }
}

// Soundboard / cabinet / pickup resonances. Fixed frequencies — they do not
// track the played pitch, which is the whole point of a body filter.

/// Concert grand: low soundboard mode ~50-60 Hz, the dense 100-500 Hz cluster,
/// and the broad treble radiation shelf.
static GRAND_BODY: [BodyPeak; 6] = [
    BodyPeak {
        freq: 57.0,
        q: 1.1,
        gain_db: 4.5,
    },
    BodyPeak {
        freq: 128.0,
        q: 1.4,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 232.0,
        q: 1.9,
        gain_db: 2.5,
    },
    BodyPeak {
        freq: 470.0,
        q: 1.6,
        gain_db: -2.5,
    },
    BodyPeak {
        freq: 1150.0,
        q: 0.9,
        gain_db: 2.0,
    },
    BodyPeak {
        freq: 3100.0,
        q: 0.8,
        gain_db: 1.5,
    },
];

/// Upright: smaller board in a closed box — less bass, a boxy midrange.
static UPRIGHT_BODY: [BodyPeak; 5] = [
    BodyPeak {
        freq: 105.0,
        q: 1.3,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 195.0,
        q: 2.4,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 340.0,
        q: 1.9,
        gain_db: -3.0,
    },
    BodyPeak {
        freq: 820.0,
        q: 1.1,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 2400.0,
        q: 0.9,
        gain_db: 2.0,
    },
];

/// Honky-tonk: an old upright — even more midrange honk, thinner bass.
static HONKY_BODY: [BodyPeak; 5] = [
    BodyPeak {
        freq: 150.0,
        q: 0.9,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 480.0,
        q: 1.5,
        gain_db: 3.5,
    },
    BodyPeak {
        freq: 900.0,
        q: 1.6,
        gain_db: 3.5,
    },
    BodyPeak {
        freq: 1900.0,
        q: 1.0,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 70.0,
        q: 0.9,
        gain_db: -5.0,
    },
];

/// Rhodes: the tonebar/harp assembly plus the magnetic pickup's mid scoop.
static RHODES_BODY: [BodyPeak; 3] = [
    BodyPeak {
        freq: 180.0,
        q: 0.8,
        gain_db: 2.5,
    },
    BodyPeak {
        freq: 700.0,
        q: 1.0,
        gain_db: -3.5,
    },
    BodyPeak {
        freq: 2600.0,
        q: 0.9,
        gain_db: 2.0,
    },
];

/// Wurlitzer: reed bar plus the amplifier/speaker in the lid.
static WURLI_BODY: [BodyPeak; 4] = [
    BodyPeak {
        freq: 400.0,
        q: 1.1,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 1000.0,
        q: 1.4,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 2600.0,
        q: 1.0,
        gain_db: 2.5,
    },
    BodyPeak {
        freq: 90.0,
        q: 0.8,
        gain_db: -4.0,
    },
];

/// Clavinet: magnetic pickup right at the string — thin bass, huge upper mid.
static CLAV_BODY: [BodyPeak; 3] = [
    BodyPeak {
        freq: 260.0,
        q: 0.7,
        gain_db: -5.0,
    },
    BodyPeak {
        freq: 1600.0,
        q: 1.0,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 3400.0,
        q: 1.2,
        gain_db: 4.0,
    },
];

/// Harpsichord: thin spruce soundboard over a shallow case.
static HARPSI_BODY: [BodyPeak; 5] = [
    BodyPeak {
        freq: 120.0,
        q: 1.9,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 285.0,
        q: 2.4,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 720.0,
        q: 1.5,
        gain_db: 2.0,
    },
    BodyPeak {
        freq: 1650.0,
        q: 1.2,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 3500.0,
        q: 1.0,
        gain_db: 2.5,
    },
];

/// Celeste: steel bars over tuned wooden resonator boxes.
static CELESTE_BODY: [BodyPeak; 3] = [
    BodyPeak {
        freq: 700.0,
        q: 1.0,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 2000.0,
        q: 0.8,
        gain_db: 2.0,
    },
    BodyPeak {
        freq: 130.0,
        q: 0.8,
        gain_db: -4.0,
    },
];

/// Toy piano: steel rods in a tiny plastic/ply box — no bass at all.
static TOY_BODY: [BodyPeak; 4] = [
    BodyPeak {
        freq: 150.0,
        q: 0.9,
        gain_db: -7.0,
    },
    BodyPeak {
        freq: 430.0,
        q: 1.4,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 1250.0,
        q: 1.2,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 2900.0,
        q: 1.0,
        gain_db: 3.0,
    },
];

/// Celeste bars: fundamental strongly dominant, upper bar modes as glitter.
static CELESTE_AMP: [f32; 6] = [1.0, 0.30, 0.14, 0.07, 0.04, 0.02];
/// Toy piano rods: nearly as much energy in the first overtone as the
/// fundamental — that clangy, pitch-ambiguous timbre.
static TOY_AMP: [f32; 6] = [0.85, 0.75, 0.45, 0.28, 0.16, 0.10];

/// Rhodes tine: the second cantilever mode (6.27x) is the bell; the third
/// (17.5x) is the metallic "tick" that only survives a hard strike.
static RHODES_EXTRAS: [(f32, f32, f32); 2] = [(6.27, 0.30, 0.10), (17.55, 0.12, 0.03)];
/// Wurlitzer reed: same cantilever family, much more damped by the lead weight.
static WURLI_EXTRAS: [(f32, f32, f32); 1] = [(6.27, 0.18, 0.08)];

fn spec(kind: PianoKind) -> Spec {
    match kind {
        PianoKind::GrandPiano => Spec::default(),

        // Shorter, stiffer strings: ~2.5x the inharmonicity, faster decay.
        PianoKind::UprightPiano => Spec {
            b_ref: 2.6e-4,
            n_partials: 26,
            detune_cents: 1.5,
            t60: 5.5,
            t60_slope: 0.75,
            // ⚠ Explicit now, and a shade above the grand: an upright's shorter,
            // stiffer strings do shed their partials faster — but 1.3 was the
            // number that silenced them, not a property of the instrument.
            partial_damp: 1.05,
            // ⚠ **Moved with the grand, and kept darker than it.** Same finding
            // (2026-09-05): 1.2 left an upright as fundamental-heavy as the grand
            // was. 1.05 against the grand's 0.95 is the boxier midrange this
            // instrument is supposed to have, rather than an absence of partials.
            amp_slope: 1.05,
            knee_range: 21.0,
            strike_pos: 0.14,
            // The same strike, lower and softer: an upright's action knocks
            // duller than a grand's, and that contrast is the point.
            noise_level: 0.26,
            noise_decay: 0.011,
            noise_freq: 2600.0,
            damper_t60: 0.11,
            body: &UPRIGHT_BODY,
            out_gain: 1.2,
            ..Spec::default()
        },

        // A neglected upright: unisons drifted ~14 cents apart, tacks on the
        // hammers (hence the high knee and loud transient), short sustain.
        PianoKind::HonkyTonk => Spec {
            b_ref: 3.2e-4,
            n_partials: 24,
            detune_cents: 14.0,
            t60: 4.2,
            t60_slope: 0.7,
            partial_damp: 0.65,
            // ⚠ **1.1, was 1.35** (2026-09-05). Mike asked for *"any other piano's
            // that are in my instruments list"*, and this one measured 0.0031 of its
            // onset energy above 2 kHz — the same sine the grand was. An old upright
            // is *duller* than a concert grand, which is what 1.1 against 0.95 says;
            // it is not an instrument with no harmonics.
            amp_slope: 1.2,
            knee_min: 4.0,
            knee_range: 22.0,
            strike_pos: 0.18,
            noise_level: 0.20,
            noise_freq: 3000.0,
            noise_bp: true,
            damper_t60: 0.10,
            body: &HONKY_BODY,
            out_gain: 1.15,
            ..Spec::default()
        },

        // Struck tine + tonebar. The tine itself is almost a pure sine; the
        // harmonics you hear are made by the asymmetric magnetic pickup, which
        // is why the tone gets mellower as the note decays.
        PianoKind::RhodesEP => Spec {
            b_ref: 1.5e-4,
            n_partials: 5,
            max_strings: 1,
            t60: 4.5,
            t60_slope: 0.55,
            partial_damp: 1.4,
            amp_slope: 2.3,
            knee_min: 0.8,
            knee_range: 9.0,
            vel_exp: 1.5,
            vel_floor: 0.05,
            strike_pos: 0.28,
            pickup: 0.30,
            noise_level: 0.05,
            noise_decay: 0.004,
            noise_freq: 3500.0,
            noise_bp: true,
            damper_t60: 0.09,
            extras: &RHODES_EXTRAS,
            body: &RHODES_BODY,
            out_gain: 1.05,
            ..Spec::default()
        },

        // Struck steel reed vibrating between electrostatic plates. Strong odd
        // harmonics (hollow, square-ish) and a hard bark when driven.
        PianoKind::WurlitzerEP => Spec {
            b_ref: 4.0e-4,
            n_partials: 14,
            max_strings: 1,
            t60: 2.6,
            t60_slope: 0.6,
            partial_damp: 1.0,
            amp_slope: 1.0,
            knee_min: 2.0,
            knee_range: 11.0,
            vel_exp: 1.6,
            vel_floor: 0.05,
            odd_bias: 0.55,
            strike_pos: 0.16,
            pickup: 0.22,
            noise_level: 0.09,
            noise_decay: 0.005,
            noise_freq: 2800.0,
            noise_bp: true,
            damper_t60: 0.08,
            extras: &WURLI_EXTRAS,
            body: &WURLI_BODY,
            out_gain: 1.2,
            ..Spec::default()
        },

        // Rubber tangent slams the string against an anvil very near the end:
        // a bright, buzzy spectrum with a weak fundamental, killed by a woven
        // yarn damper the instant the key is released. That is the funk.
        PianoKind::Clavinet => Spec {
            b_ref: 2.2e-4,
            n_partials: 28,
            max_strings: 1,
            t60: 0.9,
            t60_slope: 0.5,
            partial_damp: 0.55,
            amp_slope: 0.6,
            knee_min: 8.0,
            knee_range: 24.0,
            vel_bright: 0.75,
            vel_floor: 0.08,
            vel_exp: 1.2,
            strike_pos: 0.075,
            pickup: 0.18,
            noise_level: 0.16,
            noise_decay: 0.003,
            noise_freq: 4200.0,
            noise_bp: true,
            damper_t60: 0.045,
            body: &CLAV_BODY,
            out_gain: 1.1,
            ..Spec::default()
        },

        // Plucked, not struck: a quill plectrum releases the string. Historically
        // the key velocity barely changes the level (vel_floor 0.88) — dynamics
        // came from registration, not touch. Loud plectrum tick on release.
        PianoKind::Harpsichord => Spec {
            b_ref: 6.0e-5,
            n_partials: 30,
            max_strings: 2,
            detune_cents: 1.2,
            t60: 1.7,
            t60_slope: 0.6,
            partial_damp: 0.6,
            amp_slope: 1.05,
            knee_min: 14.0,
            knee_range: 6.0,
            vel_bright: 0.12,
            vel_floor: 0.88,
            vel_exp: 1.0,
            strike_pos: 0.10,
            noise_level: 0.20,
            noise_decay: 0.0022,
            noise_freq: 3200.0,
            noise_bp: true,
            damper_t60: 0.10,
            body: &HARPSI_BODY,
            out_gain: 1.05,
            ..Spec::default()
        },

        // Felt hammers on steel bars over wooden resonators: bar partials, not
        // string partials, and a long silvery ring.
        PianoKind::Celeste => Spec {
            model: Model::Bar,
            n_partials: 5,
            max_strings: 1,
            t60: 3.2,
            t60_slope: 0.5,
            partial_damp: 0.9,
            knee_min: 1.2,
            knee_range: 4.5,
            vel_bright: 0.8,
            vel_floor: 0.05,
            vel_exp: 1.4,
            noise_level: 0.05,
            noise_decay: 0.004,
            noise_freq: 5000.0,
            noise_bp: true,
            damper_t60: 0.16,
            bar_amps: &CELESTE_AMP,
            body: &CELESTE_BODY,
            out_gain: 0.95,
            ..Spec::default()
        },

        // Steel rods in a toy box: same bar series, but short, clangy and
        // dominated by a wooden mechanical thump.
        PianoKind::ToyPiano => Spec {
            model: Model::Bar,
            n_partials: 6,
            max_strings: 1,
            t60: 0.75,
            t60_slope: 0.45,
            partial_damp: 0.7,
            knee_min: 2.5,
            knee_range: 6.0,
            vel_floor: 0.06,
            vel_exp: 1.3,
            noise_level: 0.28,
            noise_decay: 0.010,
            noise_freq: 900.0,
            damper_t60: 0.35,
            bar_amps: &TOY_AMP,
            body: &TOY_BODY,
            out_gain: 0.95,
            ..Spec::default()
        },
    }
}

// ---------------------------------------------------------------------------
// The measured acoustic piano (`PianoParams::acoustic`)
// ---------------------------------------------------------------------------

/// One soundboard or case resonance the hammer blow rings: (Hz, relative
/// amplitude, T60 in seconds).
type Knock = (f32, f32, f32);

/// The figures the acoustic voice is built from.
///
/// ⛔⛔ **MEASURED ON VCSL, CC0** (2026-12-05; the legal register's *tuning
/// constants* flag). These were first fitted in October 2026 to a recorded
/// grand and upright from another DAW's bundled library, which the owner's
/// rules forbid in any statistic. They were measured again on the Versilian
/// Community Sample Library's two grands and two uprights (398 notes),
/// through the same descriptors run on our own output
/// (`tests/reference_piano.rs`, `zz_vcsl_piano_figures`), then checked
/// against the published physics each stands for. Each figure was either
/// confirmed by VCSL or re-set to it, and the comments below give VCSL's
/// number beside ours. Only the **measurements** crossed into this file; no
/// recording did, and none is in the repository. Where a comment further on
/// still says "the recorded grand", it is the history of the first tuning:
/// the constant it set is VCSL's now.
struct AcousticSpec {
    /// Inharmonicity, `B = b_c4 · (f0/C4)^b_exp + b_bass · (65.4/f0)²`.
    ///
    /// ⛔ **The classic voice put B at C4 at 1.0e-4; VCSL's grands measure
    /// 3.3e-4** (3.56e-4 and 2.97e-4), 1.1e-3 at C5 and 2.8e-3 at C6 — the
    /// classic figures were a third of that all the way up. Ours: 3.3e-4,
    /// 9.5e-4, 3.3e-3, inside the two grands' spread. The treble law (B
    /// doubling about every 7.7 semitones) is the published one; the second
    /// term is the wound bass strings, whose B rises again below C2 instead of
    /// falling: VCSL's grands read **1.25e-4 at A1 and 1.5e-4 at C2**, which
    /// `b_bass` 1.0e-4 meets (the law gives 1.7e-4 and 1.4e-4; it was 2.5e-5,
    /// half VCSL's bass). Too little stretch keeps the partials phase-locked,
    /// and a phase-locked harmonic stack is a pulse wave: that is the buzz.
    b_c4: f32,
    b_exp: f32,
    b_bass: f32,
    /// Hammer spectrum, `|H(f)| = (1 + (f/fc)²)^(−s/2)`: flat below `fc` Hz, then
    /// falling `6·s` dB per octave of **frequency** — not of partial number.
    ///
    /// ⛔⛔ **THE CLASSIC KNEE WAS IN PARTIAL NUMBERS, AND THAT IS WHY THE TREBLE
    /// BUZZED.** A knee at "partial 12" is 3 kHz on C4 and 25 kHz on C7, so a
    /// mezzo-forte C6 carried its 2nd–5th partials 2–4 dB under the fundamental
    /// where the recorded grand has them 12–34 dB under, and the bass had too
    /// few. Felt contact time is a property of the hammer, so its corner is in
    /// hertz (published hammer-felt studies, 1987 and 1994).
    fc: f32,
    /// The slope order at velocity 0, and how far a full blow flattens it — the
    /// felt stiffens as it compresses, so a hard blow is brighter, not just
    /// louder. Fitted at C4: s ≈ 3.75 / 3.0 / 2.0 / 1.0 for p / mf / f / ff; the law
    /// in `note_on_acoustic` gives 3.7 / 2.8 / 2.0 / 1.2.
    s_soft: f32,
    s_vel: f32,
    /// Extra slope per octave above C4 and below it. A treble hammer stays on
    /// the string for longer than one period, so it smooths away more of the
    /// note's own harmonics (fitted: s +0.4 per octave up).
    s_treble: f32,
    s_bass: f32,
    /// Hammer position as a fraction of the speaking length (~1/8: the notch
    /// at the 8th partial is visible in every recorded note).
    strike: f32,
    /// Prompt-sound T60 at C4 (seconds) and its register exponents below and
    /// above. ▶ **VCSL confirms them** through the level under the note's
    /// loudest moment at 1, 2 and 4 s, a hard blow: its grand with the pedal
    /// down reads −13 / −20 / −29 dB at C4 and −7 / −10 / −16 at A1, ours
    /// −12 / −20 / −30 and −5 / −9 / −18; at C6 −23 / −41 against ours
    /// −25 / −36.
    ///
    /// ⛔ **The grand's is 4.0, from Mike's reference** (2026-10-12): a recorded
    /// grand's middle C that he gave as *"how a piano should sound completely
    /// for about 7 seconds and fading all the way to the end"*. At 3.0 a held
    /// C4 was 8 dB under it at four seconds (−36 dB against −28 under each
    /// one's loudest moment) and 5.6 dB rms off from 0.5 s to 6 s; at 4.0 it
    /// is 1.2 dB rms off and never 2 dB — close, not on it. The upright
    /// already followed its own reference as well as any figure did.
    t60: f32,
    t60_bass: f32,
    t60_treble: f32,
    /// How fast the upper partials of one note die: `(f/f0)^−gamma` with a
    /// corner at `t60_fhi` Hz.
    ///
    /// ⛔⛔ **MIKE, 2026-10-12: THE BUZZ HAS TO FADE.** *"the buzzing sound that
    /// the 'Grand Piano' starts with (and other pianos) needs to fade out, not
    /// keep that buzzing sound throughout the entire waveform."* This was
    /// `gamma` 0.05 with the corner at 6 kHz, fitted to a recorded grand that
    /// "holds partials up to ~3 kHz at 60–100 % of the fundamental's T60" — so a
    /// partial at 2.6 kHz on middle C rang 2.5 s against the fundamental's 3,
    /// and the bright share of a note barely fell as it decayed (the grand's C4
    /// at a firm blow: 0.56 of the energy above 1.5·f0 at the strike, 0.41
    /// two seconds on). A struck string loses its upper partials first: that
    /// darkening is what makes the strike read as a strike and the tail as
    /// tone. `gamma` 0.5 and a 3 kHz corner put it back.
    ///
    /// ⚠ **The grand's is 0.75 since its T60 went to 4 s** (2026-10-12, Mike's
    /// reference): 4/3 the length on every partial would have given its buzz
    /// a third more time too. At 0.75 its partials around 2 kHz keep the
    /// length they had, and the body is what got longer.
    t60_gamma: f32,
    t60_fhi: f32,
    /// Below this frequency (Hz) a partial keeps the fundamental's length; the
    /// `gamma` law runs from here up. ⚠ **In hertz, not partial numbers** — the
    /// losses that shorten a partial (air, the board's radiation) grow with
    /// frequency, so a bass note's low partials ring as long as its
    /// fundamental. Counted in partials, `gamma` shortened C2's 3rd–9th and
    /// made the honky-tonk's bass spikier in its first half-second (pulse index
    /// 0.61 → 0.68).
    t60_fref: f32,
    /// Where the long copies stop being long (Hz). The aftersound and the
    /// second polarisation ring 3–9× the prompt sound — the published double
    /// decay, a property of the fundamental and the low partials. ⛔ They were
    /// given to every partial up to 6 kHz, so two seconds into a note its
    /// brightness was being carried by the slowest copies and climbed back up
    /// (the honky-tonk's C4: 0.45 at the strike, 0.73 at 2 s). Above this corner
    /// the extra length tapers away, `1 / (1 + (f/fc)²)`.
    after_fc: f32,
    /// Half-spread of the unison detune, cents.
    detune_cents: f32,
    /// Radiation high-pass (Hz): a soundboard radiates poorly below its first
    /// modes, which is why a piano's lowest fundamentals are weak. VCSL, the
    /// fundamental under its second partial in the first 120 ms: the grands
    /// G1 −34, A1 −29, C2 −25 dB; the uprights A1 −27, C2 −25. The grand's
    /// corner was 75 Hz, which left ours at −16 / −13 / −8: **140 Hz**, as the
    /// upright's, reads −26 / −26 / −24.
    radiation: f32,
    /// The knock: soundboard and case modes rung by the blow. ⛔ A real grand
    /// carries broadband energy between its partials from 100 Hz to 1.4 kHz in
    /// its first 30 ms at every dynamic; the classic voice carried 30–35 dB
    /// less. VCSL, the median level between the partials there, under the
    /// strongest partial: the grands **−33 dB at C4 and −27 at C6**, the
    /// uprights −32 and −22 (−12 to −29 between the two). Ours, at
    /// `knock_level` 2.0 (was 2.5): −32 and −26; the upright at 5.0 (was 4.0):
    /// −31 and −26. ⚠ The tables' spectral shape (where the modes sit) is the
    /// soundboard physics it was drawn from and was not re-measured; its level
    /// is VCSL's.
    knock: &'static [Knock],
    knock_level: f32,
    /// How the knock moves against the tone up the keyboard, as an exponent of
    /// `f0/C4`. ▶ **VCSL: both gain on the tone toward the treble**, the grands
    /// by 6 dB from C4 to C6 and the uprights by 3 to 19. The first tuning had
    /// the upright's falling away (−0.5); it is 0.0 now (flat: VCSL's two
    /// uprights disagree, +3 and +19 dB, and more lifts a forte-fortissimo
    /// treble note into the clipper), and the grand's 0.35
    /// (was 0.15).
    knock_reg: f32,
    /// Hammer-on-wire noise above `hf_freq`, which rises steeply with the blow.
    hf_noise: f32,
    hf_freq: f32,
    damper_t60: f32,
    body: &'static [BodyPeak],
    out_gain: f32,
}

/// A large soundboard: dense modes, the knock centred on 500–1400 Hz. Its level
/// is VCSL's (see `AcousticSpec::knock`).
static GRAND_KNOCK: [Knock; 18] = [
    (58.0, 0.03, 0.45),
    (79.0, 0.045, 0.40),
    (104.0, 0.07, 0.34),
    (133.0, 0.10, 0.28),
    (171.0, 0.16, 0.22),
    (218.0, 0.25, 0.17),
    (276.0, 0.38, 0.13),
    (349.0, 0.60, 0.10),
    (441.0, 0.85, 0.080),
    (556.0, 1.00, 0.064),
    (703.0, 1.00, 0.050),
    (887.0, 0.90, 0.040),
    (1120.0, 0.75, 0.031),
    (1415.0, 0.58, 0.025),
    (1790.0, 0.42, 0.020),
    (2260.0, 0.29, 0.016),
    (2860.0, 0.19, 0.013),
    (3610.0, 0.11, 0.010),
];

/// A small board in a closed case: the knock sits lower and boxier. Its level
/// is VCSL's (see `AcousticSpec::knock`).
static UPRIGHT_KNOCK: [Knock; 16] = [
    (72.0, 0.30, 0.30),
    (97.0, 0.60, 0.26),
    (124.0, 0.90, 0.22),
    (158.0, 1.00, 0.18),
    (199.0, 0.95, 0.15),
    (247.0, 0.85, 0.12),
    (305.0, 0.75, 0.095),
    (378.0, 0.70, 0.076),
    (468.0, 0.65, 0.061),
    (580.0, 0.58, 0.049),
    (720.0, 0.48, 0.039),
    (893.0, 0.38, 0.031),
    (1110.0, 0.28, 0.025),
    (1380.0, 0.20, 0.020),
    (1720.0, 0.13, 0.016),
    (2140.0, 0.08, 0.013),
];

/// The acoustic voice's soundboard colour. Gentler than the classic grand's,
/// and without its +4.5 dB at 57 Hz — that boosted exactly the fundamentals a
/// real soundboard cannot radiate.
static GRAND_ACOUSTIC_BODY: [BodyPeak; 5] = [
    BodyPeak {
        freq: 128.0,
        q: 1.4,
        gain_db: 2.0,
    },
    BodyPeak {
        freq: 232.0,
        q: 1.9,
        gain_db: 1.5,
    },
    BodyPeak {
        freq: 470.0,
        q: 1.6,
        gain_db: -2.0,
    },
    BodyPeak {
        freq: 1150.0,
        q: 0.9,
        gain_db: 1.5,
    },
    BodyPeak {
        freq: 3100.0,
        q: 0.8,
        gain_db: 1.0,
    },
];

/// Upright: the boxy midrange of a closed case.
static UPRIGHT_ACOUSTIC_BODY: [BodyPeak; 4] = [
    BodyPeak {
        freq: 195.0,
        q: 2.0,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 340.0,
        q: 1.9,
        gain_db: -2.5,
    },
    BodyPeak {
        freq: 820.0,
        q: 1.1,
        gain_db: 2.5,
    },
    BodyPeak {
        freq: 2400.0,
        q: 0.9,
        gain_db: 1.5,
    },
];

/// Honky-tonk: the classic honk without the classic 70 Hz cut, which the
/// radiation high-pass now does.
static HONKY_ACOUSTIC_BODY: [BodyPeak; 4] = [
    BodyPeak {
        freq: 150.0,
        q: 0.9,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 480.0,
        q: 1.5,
        gain_db: 3.5,
    },
    BodyPeak {
        freq: 900.0,
        q: 1.6,
        gain_db: 3.5,
    },
    BodyPeak {
        freq: 1900.0,
        q: 1.0,
        gain_db: 3.0,
    },
];

/// The three hammered kinds, in the order their bodies follow the classic ones
/// in `PianoVoice::bodies`.
const ACOUSTIC_KINDS: [PianoKind; 3] = [
    PianoKind::GrandPiano,
    PianoKind::UprightPiano,
    PianoKind::HonkyTonk,
];

fn acoustic_spec(kind: PianoKind) -> Option<AcousticSpec> {
    let grand = AcousticSpec {
        b_c4: 3.3e-4,
        b_exp: 1.55,
        b_bass: 1.0e-4,
        fc: 700.0,
        s_soft: 4.6,
        s_vel: 3.6,
        s_treble: 0.4,
        s_bass: 0.15,
        strike: 0.12,
        t60: 4.0,
        t60_bass: 0.6,
        t60_treble: 0.85,
        t60_gamma: 0.75,
        t60_fhi: 3000.0,
        t60_fref: 600.0,
        after_fc: 1000.0,
        detune_cents: 0.5,
        radiation: 140.0,
        knock: &GRAND_KNOCK,
        knock_level: 2.0,
        knock_reg: 0.35,
        hf_noise: 0.5,
        hf_freq: 3000.0,
        damper_t60: 0.13,
        body: &GRAND_ACOUSTIC_BODY,
        out_gain: 0.38,
    };
    match kind {
        PianoKind::GrandPiano => Some(grand),
        // Shorter, stiffer strings on a small board in a box: more stretch in
        // the bass, a softer, darker hammer, a quicker decay and almost no
        // radiated fundamental below C3. VCSL's uprights: B 3.3e-4 at C4,
        // 9.2e-4 at C5, 2.55e-3 at C6 (ours 3.29e-4, 9.14e-4, 2.56e-3 with
        // `b_c4` 3.3e-4 and `b_exp` 1.5; they were 3.0e-4 and 1.6), and
        // 1.3e-4 at C2 on the one whose bass resolved (`b_bass` 9.0e-5).
        PianoKind::UprightPiano => Some(AcousticSpec {
            b_c4: 3.3e-4,
            b_exp: 1.5,
            b_bass: 9.0e-5,
            fc: 450.0,
            s_soft: 4.9,
            strike: 0.13,
            t60: 3.0,
            t60_bass: 0.55,
            t60_treble: 0.8,
            // the grand's 0.75 pairs with its longer 4 s; these keep 3 s and 2 s
            t60_gamma: 0.5,
            detune_cents: 0.8,
            radiation: 140.0,
            knock: &UPRIGHT_KNOCK,
            knock_level: 5.0,
            knock_reg: 0.0,
            hf_noise: 0.35,
            hf_freq: 2500.0,
            damper_t60: 0.11,
            body: &UPRIGHT_ACOUSTIC_BODY,
            // ⚠ Its own, not the grand's 0.38: with the knock gaining toward the
            // treble as VCSL's uprights do, a forte-fortissimo A5 reached 0.95.
            out_gain: 0.33,
            ..grand
        }),
        // A neglected upright: unisons drifted ~14 cents apart, hardened
        // (tacked) hammers, a short sustain.
        PianoKind::HonkyTonk => Some(AcousticSpec {
            b_c4: 3.6e-4,
            b_exp: 1.6,
            b_bass: 1.4e-4,
            fc: 850.0,
            s_soft: 4.0,
            s_vel: 3.4,
            strike: 0.14,
            t60: 2.0,
            t60_bass: 0.55,
            t60_treble: 0.8,
            // the grand's 0.75 pairs with its longer 4 s; these keep 3 s and 2 s
            t60_gamma: 0.5,
            detune_cents: 14.0,
            radiation: 130.0,
            knock: &UPRIGHT_KNOCK,
            knock_level: 2.5,
            knock_reg: -0.3,
            hf_noise: 0.9,
            hf_freq: 3000.0,
            damper_t60: 0.10,
            body: &HONKY_ACOUSTIC_BODY,
            ..grand
        }),
        _ => None,
    }
}

/// Measured inharmonicity for the acoustic voice; see [`AcousticSpec::b_c4`].
fn acoustic_b(a: &AcousticSpec, f0: f32) -> f32 {
    let r = (f0 / F_REF).max(1.0e-4);
    let bass = 65.4 / f0.max(1.0);
    (a.b_c4 * r.powf(a.b_exp) + a.b_bass * bass * bass).clamp(1.0e-7, 0.05)
}

/// Register-dependent inharmonicity. `B` falls toward the long wound bass
/// strings and climbs steeply through the short treble (a 1952 J. Acoust. Soc. Am. study of
/// piano strings' inharmonicity).
fn inharmonicity(b_ref: f32, f0: f32) -> f32 {
    let r = (f0 / F_REF).max(1.0e-4);
    let e = if r < 1.0 { 1.0 } else { 1.6 };
    (b_ref * r.powf(e)).clamp(1.0e-7, 0.05)
}

/// Transverse mode ratios of a free bar: `f_n/f_1 = (beta_n/beta_1)^2`, with
/// beta the roots of `cos(b)cosh(b) = 1` (the standard text on the physics of
/// Musical Instruments*). Gives 1 : 2.756 : 5.404 : 8.933 : 13.34 ...
fn bar_ratio(n: usize) -> f32 {
    const BETA: [f32; 4] = [4.730_041, 7.853_205, 10.995_608, 14.137_165];
    let bn = if (1..=4).contains(&n) {
        BETA[n - 1]
    } else {
        (2 * n.max(1) + 1) as f32 * PI * 0.5
    };
    let r = bn / BETA[0];
    r * r
}

#[inline]
fn cents_ratio(c: f32) -> f32 {
    // 2^(c/1200); |c| stays tiny so the exp is always well conditioned.
    (c.clamp(-2400.0, 2400.0) / 1200.0 * core::f32::consts::LN_2).exp()
}

/// Soft saturator with unity gain below 0.8 and a hard ceiling of 1.425 — this
/// is what makes the "output stays inside [-1.5, 1.5]" guarantee unconditional,
/// no matter what the parameters do upstream.
#[inline]
fn soft_clip(x: f32) -> f32 {
    const T: f32 = 0.8;
    let a = x.abs();
    if a <= T {
        x
    } else {
        let e = a - T;
        let y = T + e / (1.0 + e * 1.6);
        if x < 0.0 {
            -y
        } else {
            y
        }
    }
}

/// One struck/plucked keyboard note.
pub struct PianoVoice {
    sample_rate: f32,
    modes: [Mode; MAX_MODES],
    /// Each live mode's unbent frequency and T60, so the bank can be retuned
    /// while it rings. `Mode` folds both into two coefficients and there is no
    /// way back out of them — see `ModalVoice::base_f`, which is the same
    /// problem with the same answer.
    base_f: [f32; MAX_MODES],
    t60: [f32; MAX_MODES],
    /// Pitch multiplier from the wheel. 1.0 is unbent.
    bend: f32,
    n_modes: usize,
    /// One pre-built body filter per kind, so `note_on` never allocates.
    bodies: Vec<BodyFilter>,
    body_idx: usize,
    hp: Biquad,
    noise_filt: Biquad,
    rng: Rng,
    gain: f32,
    pickup: f32,
    noise_env: f32,
    noise_coef: f32,
    noise_level: f32,
    damper: f32,
    damper_coef: f32,
    gate: bool,
    /// The key is up and the pedal has been changed since
    /// (`PianoParams::repedal`).
    repedalled: bool,
    active: bool,
    follow: f32,
    follow_coef: f32,
    age: u32,
    min_age: u32,
    /// This note is the measured acoustic voice (`PianoParams::acoustic`).
    /// Every field below is read only while it is set, so the classic voice's
    /// arithmetic is untouched.
    acoustic: bool,
    /// The soundboard and case modes the blow rings, and their output gain.
    knock: [Mode; MAX_KNOCK],
    n_knock: usize,
    knock_gain: f32,
    /// The hammer's contact: the note builds over `ramp_n` samples instead of
    /// starting at full level in one.
    ramp_i: u32,
    ramp_n: u32,
    /// The soundboard coming up to speed: a dip of `bloom` below full level
    /// that relaxes by `bloom_coef` per sample.
    bloom: f32,
    bloom_coef: f32,
    /// Samples until the next sweep for decayed modes (see `cull`).
    cull_at: u32,
    /// Two-stage radiation high-pass.
    rad: [Biquad; 2],
}

impl PianoVoice {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.clamp(8000.0, 384_000.0);
        let mut v = PianoVoice {
            sample_rate: sr,
            modes: [Mode::default(); MAX_MODES],
            base_f: [0.0; MAX_MODES],
            t60: [0.0; MAX_MODES],
            bend: 1.0,
            n_modes: 0,
            bodies: Vec::new(),
            body_idx: 0,
            hp: Biquad::default(),
            noise_filt: Biquad::default(),
            rng: Rng::new(0x0050_A1AD),
            gain: 0.0,
            pickup: 0.0,
            noise_env: 0.0,
            noise_coef: 0.0,
            noise_level: 0.0,
            damper: 1.0,
            damper_coef: 0.0,
            repedalled: false,
            acoustic: false,
            knock: [Mode::default(); MAX_KNOCK],
            n_knock: 0,
            knock_gain: 0.0,
            ramp_i: 0,
            ramp_n: 0,
            bloom: 0.0,
            bloom_coef: 0.0,
            cull_at: 0,
            rad: [Biquad::default(); 2],
            gate: false,
            active: false,
            follow: 0.0,
            follow_coef: 0.0,
            age: 0,
            min_age: 0,
        };
        v.rebuild(sr);
        v
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.clamp(8000.0, 384_000.0);
        self.sample_rate = sr;
        self.rebuild(sr);
        self.reset();
    }

    /// Allocates the per-kind body filters and the fixed filters. Only ever
    /// called from `new` / `set_sample_rate`.
    fn rebuild(&mut self, sr: f32) {
        // ⚠ The acoustic voice's bodies follow the classic ones, in
        // `ACOUSTIC_KINDS` order, so a classic kind's index is unchanged.
        self.bodies = PianoKind::ALL
            .iter()
            .map(|k| BodyFilter::new(spec(*k).body, sr))
            .chain(
                ACOUSTIC_KINDS
                    .iter()
                    .filter_map(|k| acoustic_spec(*k).map(|a| BodyFilter::new(a.body, sr))),
            )
            .collect();
        // DC blocker: the asymmetric pickup model would otherwise offset.
        self.hp.highpass(18.0, 0.6, sr);
        self.noise_filt.lowpass(2000.0, 0.7, sr);
        // ~60 ms peak follower, used only to retire silent voices.
        self.follow_coef = (-1.0 / (0.06 * sr)).exp();
        self.min_age = (0.05 * sr) as u32;
    }

    pub fn note_on(&mut self, freq_hz: f32, velocity: f32, p: &PianoParams, rng: &mut Rng) {
        if p.acoustic {
            if let Some(a) = acoustic_spec(p.kind) {
                self.note_on_acoustic(freq_hz, velocity, p, rng, &a);
                return;
            }
        }
        self.reset();
        let sr = self.sample_rate;
        let f0 = freq_hz.clamp(16.0, (sr * 0.4).min(8000.0));
        let vel = velocity.clamp(0.0, 1.0);
        let s = spec(p.kind);
        self.body_idx = p.kind.index();
        // Bigger excursion drives the pickup further into its nonlinear region.
        self.pickup = s.pickup * (0.35 + 0.65 * vel);
        // Fresh deterministic stream per note: repeats differ, renders repeat.
        self.rng = Rng::new(rng.next_u64());

        // Level: how far velocity moves loudness. Harpsichords barely move.
        let level =
            (s.vel_floor + (1.0 - s.vel_floor) * vel.powf(s.vel_exp.max(0.1))).clamp(0.0, 1.0);

        // Hammer hardness: the knee (in partial numbers) above which the
        // excitation rolls off at 12 dB/oct. Rises steeply with velocity, so a
        // hard strike is *brighter*, not merely louder.
        let vb = (1.0 - s.vel_bright) + s.vel_bright * vel;
        let hm = 0.5 * (4.0f32).powf(p.hardness.clamp(0.0, 1.0));
        let knee = ((s.knee_min + s.knee_range * vb.powf(1.8)) * hm).clamp(0.5, 200.0);

        // Cheaper in the treble: high notes need far fewer partials.
        let scale = (F_REF / f0).clamp(0.02, 50.0).powf(0.45);
        let np =
            (((s.n_partials as f32) * scale).round() as i32).clamp(3, s.n_partials as i32) as usize;

        // Unison count by register: single wound strings at the bottom, two in
        // the low tenor, three from roughly C2 up.
        let mut ncopies = if f0 < 60.0 {
            1
        } else if f0 < 120.0 {
            2
        } else {
            3
        }
        .min(s.max_strings);
        let mut dcents = s.detune_cents * p.detune.clamp(0.0, 4.0);
        if s.max_strings > 1 && ncopies < 2 {
            // A lone bass string still shows two-stage decay: its vertical and
            // horizontal polarisations differ slightly in pitch and damping.
            ncopies = 2;
            dcents = 0.35 * p.detune.clamp(0.0, 4.0);
        }

        // Copy 0 is the prompt sound (loud, fast); the last is the aftersound.
        let det: [f32; 3] = match ncopies {
            1 => [0.0, 0.0, 0.0],
            2 => [-0.5 * dcents, 0.5 * dcents, 0.0],
            _ => [-dcents, 0.0, dcents],
        };
        // ⚠ **The launch amplitudes the header states: 0 dB and −3 dB.** At 0.85
        // and 0.70 the two slow copies together outweighed the fast one more than
        // two to one, so the aftersound dominated the onset and the knee stayed
        // shallow even once the prompt decay was corrected. −3 dB and −6 dB put
        // the prompt sound in front, where a hammer strike is.
        let camp: [f32; 3] = match ncopies {
            1 => [1.0, 0.0, 0.0],
            2 => [1.0, 0.71, 0.0],
            _ => [1.0, 0.71, 0.50],
        };
        // ⛔⛔ **THE PROMPT SOUND WAS NOT PROMPT, AND THAT IS THE MISSING
        // ATTACK** — Mike, 2026-09-01: *"they start off with a guitar type of
        // sound instead of the sound you get when you press a key."* Measured in
        // 5 ms slices, a grand's first 120 ms was **flat**: 0.593, 0.527, 0.587,
        // 0.593, 0.536 … no knock, no knee, just a tone arriving at full level.
        //
        // ▶ This array is what the header calls the piano's *double decay*, and
        // at `0.40` the prompt copy's T60 was 0.40 × 8 s = **3.2 seconds**. A
        // decay measured in seconds cannot put a knee in the first tenth of one.
        // Published measurements of coupled unison strings put the prompt sound
        // dying **five to ten times faster** than the aftersound, because in-phase
        // motion couples strongly to the bridge and out-of-phase motion does not.
        // At 0.15 the prompt copy is ~1.2 s and the knee lands where a listener
        // hears the hammer.
        // ⚠ **The prompt copies are scaled by `prompt_decay`; the aftersound is
        // not.** The slowest copy *is* the aftersound, and shortening it would be
        // shortening the note rather than sharpening its knee.
        // ⚠ **NaN-safe, because bare `f32::clamp` passes NaN THROUGH.** Every
        // other engine sanitises through a helper for exactly this reason
        // (`bowed::cl`, `impact::san`, `reed::fin`). These two are new fields and
        // went in with the bare form; today a NaN is only swallowed downstream by
        // `resonator.rs`'s `f32::max`, which is luck rather than design, and the
        // NaN sweep loops `0..8` so it never reaches them.
        let sane = |x: f32, lo: f32, hi: f32, dflt: f32| {
            if x.is_finite() {
                x.clamp(lo, hi)
            } else {
                dflt
            }
        };
        let prompt = sane(p.prompt_decay, 0.05, 4.0, 1.0);
        let damp = sane(p.damp, 0.05, 3.0, 1.0);
        // ⛔⛔ **0.15 AND 0.55, BECAUSE THE COMMENT ABOVE ASKED FOR 0.15 AND THE
        // CODE SAID 0.40** (2026-09-05). The note cites the published coupled-string
        // measurements — the prompt sound dies *five to ten times* faster than the
        // aftersound — and then set a ratio of 0.40, which at a grand's 8 s T60 is
        // a "prompt" decay of **3.2 seconds**. Nothing that slow can put a knee in
        // the first tenth of a second, and `probe_the_attack` measured the result:
        // 0.631, 0.636, 0.627 … a note whose second 5 ms is louder than its first.
        // 0.15 is 1.2 s, which is the five-to-ten the note was always describing.
        let ct60: [f32; 3] = match ncopies {
            1 => [1.0, 0.0, 0.0],
            2 => [0.18 * prompt, 1.0, 0.0],
            _ => [0.15 * prompt, 0.55 * prompt, 1.0],
        };

        let b = inharmonicity(s.b_ref, f0) * p.inharmonicity.clamp(0.0, 4.0);
        // Two constraints, in this order:
        //
        // 1. Every pole radius must stay strictly inside the unit circle *in
        //    f32*. `Mode` uses `r = exp(-6.9078/(T60*sr))`, so the exponent is
        //    what has to stay resolvable: 6e-7 puts `r` about ten f32 ulps
        //    below 1.0 even at 384 kHz, which is ample.
        // 2. The ceiling must be reached at *every* supported rate, or the same
        //    note decays differently at 44.1 kHz and 192 kHz. 6.9078/(6e-7*sr)
        //    is 261 s at 44.1 kHz and still 30.0 s at 384 kHz, so the 30 s
        //    musical ceiling always wins and the tail is rate-independent.
        let t60_cap = (6.9078 / (6.0e-7 * sr)).min(30.0);
        let t60_0 =
            (s.t60 * (F_REF / f0).clamp(0.02, 50.0).powf(s.t60_slope) * p.decay.clamp(0.1, 8.0))
                .clamp(0.01, t60_cap);
        let nyq = sr * 0.42;
        // Small per-note jitter, so repeats are not clones. ⚠ `alpha` is the
        // contact point; `jitter` scales each string's **detune**, which is what
        // makes one key sound freshly tuned rather than sampled.
        let alpha = (s.strike_pos * self.rng.range(0.9, 1.1)).clamp(0.02, 0.5);
        // ⛔ **±10%, not ±25%** (2026-09-05). A quarter either way on a 0.9-cent
        // detune is a beat rate that wanders between notes, and with the
        // fundamental as exposed as it was that read as *"a wobble type of
        // shakiness"*. Real unisons are tuned tighter than a quarter of their own
        // offset.
        let jitter: [f32; 3] = [
            self.rng.range(0.9, 1.1),
            self.rng.range(0.9, 1.1),
            self.rng.range(0.9, 1.1),
        ];

        let mut idx = 0usize;
        let mut l1 = 0.0f32;
        'partials: for n in 1..=np {
            let nn = n as f32;
            let ratio = match s.model {
                // f_n = n * sqrt(1 + B n^2) — the stretched piano series.
                Model::Stiff => nn * (1.0 + b * nn * nn).sqrt(),
                Model::Bar => bar_ratio(n),
            };
            let f = f0 * ratio;
            if f >= nyq {
                break;
            }
            let mut a = match s.model {
                Model::Stiff => {
                    // Strike-point comb: a hammer at alpha cannot excite the
                    // partials with a node there (the classic 1/8 notch).
                    let comb = (PI * nn * alpha).sin().abs().max(0.02);
                    comb / nn.powf(s.amp_slope.max(0.05))
                }
                Model::Bar => s.bar_amps.get(n - 1).copied().unwrap_or(0.02),
            };
            // Hammer contact time: a finite-width, compliant hammer is a
            // low-pass on the excitation, and velocity is what moves its corner.
            let k = ratio / knee;
            a /= 1.0 + k * k;
            if n % 2 == 0 {
                a *= (1.0 - s.odd_bias).max(0.0);
            }
            if a < 1.0e-4 {
                continue;
            }
            let pt60 = (t60_0 * ratio.powf(-s.partial_damp * damp)).clamp(0.01, t60_cap);
            for c in 0..ncopies {
                if idx >= CLASSIC_MAX_MODES {
                    break 'partials;
                }
                let fc = f * cents_ratio(det[c] * jitter[c]);
                if !(1.0..nyq).contains(&fc) {
                    continue;
                }
                let amp = a * camp[c];
                let ct = (pt60 * ct60[c]).clamp(0.01, t60_cap);
                self.modes[idx].set(fc, ct, sr);
                self.base_f[idx] = fc;
                self.t60[idx] = ct;
                // Mode's impulse response peaks at energy/sin(w), so pre-scale
                // by sin(w) to get exactly `amp` regardless of frequency.
                self.modes[idx].strike(amp * (2.0 * PI * fc / sr).sin());
                l1 += amp;
                idx += 1;
            }
        }

        // Extra inharmonic partials (Rhodes bell / tine tick, Wurlitzer reed).
        for &(r, ea, et) in s.extras {
            if idx >= CLASSIC_MAX_MODES {
                break;
            }
            let f = f0 * r;
            if !(1.0..nyq).contains(&f) {
                continue;
            }
            // The bell only really speaks when the tine is hit hard.
            let a = ea * (0.04 + 0.96 * vel * vel * vel);
            let et60 = (t60_0 * et).clamp(0.01, t60_cap);
            self.modes[idx].set(f, et60, sr);
            self.base_f[idx] = f;
            self.t60[idx] = et60;
            self.modes[idx].strike(a * (2.0 * PI * f / sr).sin());
            l1 += a;
            idx += 1;
        }

        self.n_modes = idx;
        // Sum of |partial| is a hard bound on the modal sum, so normalising by
        // it makes the pre-saturator level predictable at every pitch.
        self.gain = 0.9 / l1.max(1.0e-6) * level * s.out_gain;

        // Hammer thump / plectrum tick.
        self.noise_level = s.noise_level
            * p.hammer_noise.clamp(0.0, 2.0)
            * (0.25 + 0.75 * vel)
            * (0.2 + 0.8 * level);
        self.noise_env = 1.0;
        self.noise_coef = (-6.9078 / (s.noise_decay * sr).max(1.0)).exp();
        let nf = (s.noise_freq * (0.6 + 0.8 * vel)).clamp(60.0, sr * 0.4);
        if s.noise_bp {
            self.noise_filt.bandpass(nf, 1.1, sr);
        } else {
            self.noise_filt.lowpass(nf, 0.7, sr);
        }

        // Damper felt: heavier in the bass, and the top ~octave of a real piano
        // has no dampers at all, so it is left to ring.
        let dscale = (80.0 / f0).clamp(0.7, 2.2) * if f0 > 2000.0 { 5.0 } else { 1.0 };
        let dt = (s.damper_t60 * dscale * p.release.clamp(0.05, 10.0)).clamp(0.005, 8.0);
        self.damper_coef = (-6.9078 / (dt * sr).max(1.0)).exp();
        self.damper = 1.0;

        self.gate = true;
        self.repedalled = false;
        self.active = self.n_modes > 0 || self.noise_level > 0.0;
        self.age = 0;
        self.follow = 1.0;
    }

    /// The measured acoustic piano. See [`AcousticSpec`] for where each figure
    /// comes from; this is where they meet.
    ///
    /// ⚠ **Draws exactly one value from `rng`, as the classic `note_on` does**,
    /// so a voice's stream of notes stays aligned whichever voice plays them.
    fn note_on_acoustic(
        &mut self,
        freq_hz: f32,
        velocity: f32,
        p: &PianoParams,
        rng: &mut Rng,
        a: &AcousticSpec,
    ) {
        /// Partials considered per string before the frequency ceiling ends
        /// the loop. Ninety reaches 3 kHz on the bottom A.
        const MAX_PARTIALS: usize = 90;

        self.reset();
        let sane = |x: f32, lo: f32, hi: f32, dflt: f32| {
            if x.is_finite() {
                x.clamp(lo, hi)
            } else {
                dflt
            }
        };
        let sr = self.sample_rate;
        let f0 = sane(freq_hz, 16.0, (sr * 0.4).min(8000.0), F_REF);
        let vel = sane(velocity, 0.0, 1.0, 0.0);
        let s = spec(p.kind);
        self.acoustic = true;
        self.body_idx = PianoKind::ALL.len()
            + ACOUSTIC_KINDS
                .iter()
                .position(|k| *k == p.kind)
                .unwrap_or(0);
        self.pickup = 0.0;
        self.rng = Rng::new(rng.next_u64());

        // Loudness against velocity: the classic voice's law, which the
        // dynamics of every existing song were set against.
        let level =
            (s.vel_floor + (1.0 - s.vel_floor) * vel.powf(s.vel_exp.max(0.1))).clamp(0.0, 1.0);

        // The hammer: a corner in hertz and a slope that flattens as the blow
        // hardens. `hardness` moves the corner ±0.8 octave and the slope with it.
        let hard = sane(p.hardness, 0.0, 1.0, 0.5) - 0.5;
        // The corner climbs with the register: a treble hammer is smaller and
        // harder (fitted: ~600 Hz across the bass, 1.0–1.2 kHz at C5–C6).
        let fexp = if f0 > F_REF { 0.4 } else { 0.08 };
        let fc = a.fc * (f0 / F_REF).powf(fexp) * (1.6 * hard).exp2();
        let oct = (f0 / F_REF).log2();
        let register = if oct > 0.0 {
            a.s_treble * oct
        } else {
            -a.s_bass * oct
        };
        let slope = (a.s_soft - a.s_vel * vel.powf(1.2) + register - 1.2 * hard).clamp(0.4, 8.0);

        // Strings per note: one wound string at the bottom (its two
        // polarisations give the double decay), two in the low tenor, three
        // from about A2 up.
        let dmul = sane(p.detune, 0.0, 4.0, 1.0);
        let d = a.detune_cents * dmul;
        let prompt = sane(p.prompt_decay, 0.05, 4.0, 1.0);
        let j = [
            self.rng.range(0.9, 1.1),
            self.rng.range(0.9, 1.1),
            self.rng.range(0.9, 1.1),
        ];
        // ⚠ **Each string has its own stiffness**, ±2 %: the strings of a unison
        // are never identical wire, so their partials drift apart by an amount
        // that grows with partial number. Without it every partial beats at the
        // same relative rate and the unison reads as a chorus effect.
        let eps = [
            self.rng.range(-0.02, 0.02),
            self.rng.range(-0.02, 0.02),
            self.rng.range(-0.02, 0.02),
        ];
        // Copy 0 is the prompt sound, the last is the aftersound (the published coupled-string model):
        // launch levels and T60 multiples measured off the recorded grand's
        // early and late slopes. ⚠ **The gap between them grows up the
        // keyboard**: the recorded C4 decays at much the same rate early and
        // late, while C5 and C6 fall away fast and then hang on for 5–20 s.
        let after = (4.0 * (f0 / F_REF).max(0.5).sqrt()).clamp(3.0, 9.0);
        let (ncopies, det, camp, ct60): (usize, [f32; 3], [f32; 3], [f32; 3]) = if f0 < 60.0 {
            (
                2,
                [0.0, 0.35 * dmul * j[1], 0.0],
                [1.0, 0.55, 0.0],
                [prompt, 3.0, 0.0],
            )
        } else if f0 < 120.0 {
            (
                2,
                [-0.5 * d * j[0], 0.5 * d * j[1], 0.0],
                [1.0, 0.75, 0.0],
                [prompt, 3.0, 0.0],
            )
        } else {
            (
                3,
                [-d * j[0], 0.2 * d * j[1], d * j[2]],
                [1.0, 0.8, 0.6],
                [prompt, 1.6 * prompt, after],
            )
        };
        let full: f32 = camp[..ncopies].iter().sum();

        let t60_cap = (6.9078 / (6.0e-7 * sr)).min(30.0);
        let rexp = if f0 > F_REF { a.t60_treble } else { a.t60_bass };
        let t60_0 =
            (a.t60 * (F_REF / f0).powf(rexp) * sane(p.decay, 0.1, 8.0, 1.0)).clamp(0.01, t60_cap);
        let damp = sane(p.damp, 0.05, 3.0, 1.0);
        let b = acoustic_b(a, f0) * sane(p.inharmonicity, 0.0, 4.0, 1.0);
        let nyq = sr * 0.42;
        let top = nyq.min(12_000.0);
        let alpha = (a.strike * self.rng.range(0.94, 1.06)).clamp(0.02, 0.5);
        // How many partials sit level under the hammer's corner: the run the
        // dispersive phase below is spread across.
        let n_flat = (fc / f0).clamp(4.0, 40.0);
        let phase0 = TAU * self.rng.next_f32();

        let mut idx = 0usize;
        let (mut l1, mut l2) = (0.0f32, 0.0f32);
        'partials: for n in 1..=MAX_PARTIALS {
            let nn = n as f32;
            let f = f0 * nn * (1.0 + b * nn * nn).sqrt();
            if f >= top {
                break;
            }
            // The strike point's notches — the 8th partial of a hammer at 1/8
            // is all but missing — filled in a little because a hammer is a
            // few centimetres wide rather than a point.
            //
            // ⚠ **Only the notches, not the comb's rise.** Below its first
            // peak `sin(nπα)` climbs 6 dB per octave, and the recorded notes do
            // not: fitted with and without it, they were matched better without
            // it (3.4 dB against 4.6 dB rms at C4 mf, and the same at nearly
            // every note). Above `n = 1/2α` the full comb applies.
            let x = PI * nn * alpha;
            let sn = x.sin().abs() / x.min(0.5 * PI).sin();
            let comb = (sn * sn + 0.01).sqrt().min(1.0);
            // The felt's spectrum, a Butterworth-shaped corner at `fc`.
            let amp = comb / (1.0 + (f / fc).powf(2.0 * slope)).sqrt();
            if amp < 2.0e-4 {
                continue;
            }
            // ⚠ **Each partial reaches the listener with its own phase.** Struck
            // in phase, a run of level partials sums to one narrow pulse every
            // period: the classic voice measured a crest factor of 3.6–3.9 on
            // middle C against the recorded grand's 2.0–2.6. Between the bridge
            // and the air is a soundboard, a stiff plate on which bending waves
            // travel at a speed that grows with frequency — dispersive — so the
            // phase it lends each partial curves with frequency. A quadratic
            // curve across the partials under the hammer's corner is that
            // dispersion, and it is also the textbook lowest-crest phase for a
            // flat run of tones (a 1970 low-crest phase schedule); a little jitter per strike
            // keeps repeats from being clones. One phase per partial, shared by
            // its strings, because the hammer strikes them together.
            let phase = phase0 + PI * nn * nn / n_flat + 0.5 * PI * (self.rng.next_f32() - 0.5);
            let hi = f * damp / a.t60_fhi;
            let above = (f / f0.max(a.t60_fref)).max(1.0);
            let pt = t60_0 * above.powf(-a.t60_gamma * damp) / (1.0 + hi * hi).sqrt();
            // ⚠ High partials die in a fraction of a second, where the beating
            // and the double decay are inaudible, so they get fewer copies —
            // that is what keeps a bass note inside `MAX_MODES` — at the
            // partial's full launch level.
            let pick: &[usize] = match (ncopies, f < 3000.0, f < 6000.0) {
                (3, true, _) => &[0, 1, 2],
                (_, true, _) => &[0, 1],
                (3, false, true) => &[0, 2],
                (_, false, true) => &[0, 1],
                _ => &[0],
            };
            let used: f32 = pick.iter().map(|&c| camp[c]).sum();
            for &c in pick {
                if idx >= MAX_MODES {
                    break 'partials;
                }
                let bc = b * (1.0 + eps[c]);
                let fcopy = f0 * nn * (1.0 + bc * nn * nn).sqrt() * cents_ratio(det[c]);
                if !(1.0..nyq).contains(&fcopy) {
                    continue;
                }
                let ca = amp * camp[c] * full / used.max(1.0e-6);
                // ⚠ The long copies are long for the low partials only — see
                // `AcousticSpec::after_fc`. The prompt copy keeps its own length.
                let mult = if pick.len() == 1 {
                    1.6
                } else {
                    let lift = 1.0 / (1.0 + (fcopy / a.after_fc).powi(2));
                    ct60[0] + (ct60[c] - ct60[0]).max(0.0) * lift
                };
                let ct = (pt * mult).clamp(0.01, t60_cap);
                self.modes[idx].set(fcopy, ct, sr);
                self.base_f[idx] = fcopy;
                self.t60[idx] = ct;
                self.modes[idx].strike_phased(ca, phase, TAU * fcopy / sr);
                l1 += ca;
                l2 += ca * ca;
                idx += 1;
            }
        }
        self.n_modes = idx;
        // ⚠ **Between the peak bound and the energy**: L1 alone (the classic
        // rule) made every rich bass note quieter than a thin treble one by the
        // number of its partials.
        self.gain = 0.9 / (l1 * l2.sqrt()).sqrt().max(1.0e-6) * level * a.out_gain;

        // The knock. Where the bridge meets the board differs from key to key,
        // so each strike rings the board's modes in its own proportions.
        let kn = sane(p.hammer_noise, 0.0, 2.0, 1.0);
        let mut ksum = 0.0f32;
        for &(kf, ka, kt) in a.knock {
            if self.n_knock >= MAX_KNOCK || kf >= nyq {
                break;
            }
            let sign = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
            let amp = ka * self.rng.range(0.6, 1.4) * sign;
            let m = &mut self.knock[self.n_knock];
            m.set(kf, kt, sr);
            m.strike(amp * (TAU * kf / sr).sin());
            ksum += amp.abs();
            self.n_knock += 1;
        }
        // ⚠ **Relatively louder up the keyboard**: the board's thump is much the
        // same for every key, while a treble string carries far less energy
        // than a bass one — the recorded C6 puts 10–17 dB-down knock under a
        // tone that C4 puts at 17–22 dB down.
        let reg = (f0 / F_REF).clamp(0.25, 5.0).powf(a.knock_reg);
        self.knock_gain = a.knock_level * kn * level * reg * a.out_gain / ksum.max(1.0e-6);

        // Felt on wire: tens of milliseconds of noise above `hf_freq`. ⚠ **The
        // eighth power is measured, not chosen**: the recorded grand's 6–11 kHz
        // attack noise sits ~62 dB under the tone at mf and ~28 dB under it at
        // ff, a 34 dB swing across a velocity ratio of 1.7 — the felt goes from
        // compliant to hard as it compresses.
        self.noise_level = a.hf_noise * kn * level * a.out_gain * vel.powi(8);
        self.noise_env = 1.0;
        self.noise_coef = (-6.9078 / (0.02 * sr).max(1.0)).exp();
        self.noise_filt.highpass(a.hf_freq.min(sr * 0.4), 0.7, sr);

        // The hammer's contact and the board's first response: the recorded
        // notes are 15–30 dB down in their first 2 ms and reach full level after
        // ~16 ms at C2, ~10 ms at C4 and ~4 ms at C6. The classic voice took one
        // sample. A raised-cosine rise of 12 ms at C2 to 3 ms at C6, a little
        // shorter for a harder blow.
        let tau = (0.006 * (F_REF / f0).sqrt() * (1.15 - 0.3 * vel)).clamp(0.0008, 0.014);
        self.ramp_n = ((tau * sr) as u32).max(1);
        self.ramp_i = 0;
        // ⚠ **And then the board blooms.** A soundboard is a resonator with a Q
        // of 20–50, so the sound it radiates takes tens of milliseconds to come
        // up to the strings' level: the recorded C4 and C5 peak 28–68 ms after
        // the strike, 2–4 dB above their first 25 ms. It fades out between C5
        // and C6, where the recording peaks within 4 ms.
        self.bloom = 0.35 * (1.0 - (f0 / 523.25).log2().clamp(0.0, 1.0));
        self.bloom_coef = (-1.0 / (0.02 * sr)).exp();

        for r in &mut self.rad {
            r.highpass(a.radiation, 0.9, sr);
        }

        let dscale = (80.0 / f0).clamp(0.7, 2.2) * if f0 > 2000.0 { 5.0 } else { 1.0 };
        let dt = (a.damper_t60 * dscale * sane(p.release, 0.05, 10.0, 1.0)).clamp(0.005, 8.0);
        self.damper_coef = (-6.9078 / (dt * sr).max(1.0)).exp();
        self.damper = 1.0;

        self.gate = true;
        self.repedalled = false;
        self.active = self.n_modes > 0 || self.noise_level > 0.0;
        self.age = 0;
        self.follow = 1.0;
    }

    pub fn note_off(&mut self) {
        self.gate = false;
    }

    /// The pedal is changed (`PianoParams::repedal`): a note whose key is up
    /// is damped from now. A key still held is not.
    pub fn change_pedal(&mut self) {
        if !self.gate {
            self.repedalled = true;
        }
    }

    /// Retune every string partial to `ratio` x its struck pitch, mid-ring.
    ///
    /// ⚠ **The soundboard does not move with it.** `bodies` is the instrument's
    /// fixed resonance and a bent note does not resize a Rhodes' tone bar.
    ///
    /// ⚠ **Guarded on no-change**, so an unbent voice never touches a
    /// coefficient and the offline render stays bit-identical.
    pub fn set_bend(&mut self, ratio: f32) {
        if !ratio.is_finite() || ratio <= 0.0 || ratio == self.bend {
            return;
        }
        let was = self.bend;
        self.bend = ratio;
        for i in 0..self.n_modes {
            // ⛔ **Level corrected with the pitch — see `Mode::bend`.**
            self.modes[i].bend(self.base_f[i], self.t60[i], was, ratio, self.sample_rate);
        }
    }

    #[inline]
    pub fn render(&mut self, p: &PianoParams) -> f32 {
        if !self.active {
            return 0.0;
        }

        let mut sum = 0.0f32;
        for m in self.modes[..self.n_modes].iter_mut() {
            sum += m.process();
        }
        let mut x = sum * self.gain;

        if self.acoustic {
            let mut k = 0.0f32;
            for m in self.knock[..self.n_knock].iter_mut() {
                k += m.process();
            }
            x += k * self.knock_gain;
            // Felt on wire happens during the contact, so it rises with it.
            if self.noise_env > 1.0e-5 {
                x +=
                    self.noise_filt.process(self.rng.bipolar()) * self.noise_env * self.noise_level;
                self.noise_env *= self.noise_coef;
            }
            // The hammer's contact: a raised-cosine rise over its duration.
            if self.ramp_i < self.ramp_n {
                let t = self.ramp_i as f32 / self.ramp_n as f32;
                x *= 0.5 - 0.5 * (PI * t).cos();
                self.ramp_i += 1;
            }
            if self.bloom > 1.0e-4 {
                x *= 1.0 - self.bloom;
                self.bloom *= self.bloom_coef;
            }
            if self.cull_at == 0 {
                self.cull_at = 32;
                self.cull();
            }
            self.cull_at -= 1;
        }

        if !self.acoustic && self.noise_env > 1.0e-5 {
            x += self.noise_filt.process(self.rng.bipolar()) * self.noise_env * self.noise_level;
            self.noise_env *= self.noise_coef;
        }

        // Asymmetric pickup: amplitude-dependent, so the even-harmonic "bark"
        // is loud at the attack and gone by the time the note has decayed.
        if self.pickup > 0.0 {
            let c = x.clamp(-2.0, 2.0);
            x = c + self.pickup * c * c;
        }

        if !self.gate && !p.sustain_pedal && (!p.repedal || self.repedalled) {
            self.damper *= self.damper_coef;
        }
        x *= self.damper;

        let wet = self.bodies[self.body_idx].process(x);
        x += (wet - x) * p.body.clamp(0.0, 1.0);
        x = self.hp.process(x);
        if self.acoustic {
            for r in &mut self.rad {
                x = r.process(x);
            }
        }

        // Only genuinely corrupt *voice* state justifies tearing the note down.
        if !x.is_finite() {
            self.reset();
            return 0.0;
        }

        // Retire the voice once it is inaudible, so it can be stolen. This is
        // measured on `x` — before `p.level` — on purpose. `level` is a live,
        // automatable output gain: if the follower saw it, a one-second fade to
        // silence (or a muted mixer channel) would retire every held note, and
        // they would all be gone when the fader came back up.
        self.follow = self.follow * self.follow_coef + x.abs() * (1.0 - self.follow_coef);
        self.age = self.age.saturating_add(1);

        let lvl = if p.level.is_finite() {
            p.level.clamp(0.0, 4.0)
        } else {
            0.0
        };
        let out = soft_clip(x * lvl);

        if self.age > self.min_age && self.follow < 3.0e-5 {
            self.reset();
        }

        if out.is_finite() {
            out
        } else {
            0.0
        }
    }

    /// Retire every acoustic mode that has decayed below audibility.
    ///
    /// ⛔⛔ **WITHOUT THIS THE ACOUSTIC VOICE COST 5–10x THE CLASSIC ONE.** Its
    /// upper partials and its knock die in tens to hundreds of milliseconds and
    /// then keep being computed — first as inaudible, then as *denormal*
    /// floats, which x86 processes many times slower. A mode whose last two
    /// outputs are both under 1e-10 has an amplitude under ~1e-6 at every
    /// supported rate (two samples of a sinusoid cannot both sit that close to
    /// a zero crossing), more than 120 dB down, so it is swapped out of the
    /// bank. A note also gets cheaper as it rings, as a real one gets simpler.
    fn cull(&mut self) {
        const FLOOR: f32 = 1.0e-10;
        let mut i = 0;
        while i < self.n_modes {
            if self.modes[i].energy() < FLOOR {
                let last = self.n_modes - 1;
                self.modes.swap(i, last);
                self.base_f.swap(i, last);
                self.t60.swap(i, last);
                self.n_modes = last;
            } else {
                i += 1;
            }
        }
        let mut i = 0;
        while i < self.n_knock {
            if self.knock[i].energy() < FLOOR {
                let last = self.n_knock - 1;
                self.knock.swap(i, last);
                self.n_knock = last;
            } else {
                i += 1;
            }
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn reset(&mut self) {
        for m in self.modes[..self.n_modes].iter_mut() {
            m.reset();
        }
        self.n_modes = 0;
        self.bend = 1.0;
        for b in &mut self.bodies {
            b.reset();
        }
        self.hp.reset();
        self.noise_filt.reset();
        self.noise_env = 0.0;
        self.noise_level = 0.0;
        self.gain = 0.0;
        self.pickup = 0.0;
        self.damper = 1.0;
        self.gate = false;
        self.repedalled = false;
        self.active = false;
        self.follow = 0.0;
        self.age = 0;
        for m in self.knock[..self.n_knock].iter_mut() {
            m.reset();
        }
        self.n_knock = 0;
        self.knock_gain = 0.0;
        self.acoustic = false;
        self.ramp_i = 0;
        self.ramp_n = 0;
        self.bloom = 0.0;
        self.cull_at = 0;
        for r in &mut self.rad {
            r.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::dominant_bin;

    const SR: f32 = 48_000.0;

    fn render(kind: PianoKind, f0: f32, vel: f32, n: usize) -> Vec<f32> {
        render_with(
            &PianoParams {
                kind,
                ..Default::default()
            },
            f0,
            vel,
            n,
        )
    }

    fn render_with(p: &PianoParams, f0: f32, vel: f32, n: usize) -> Vec<f32> {
        let mut v = PianoVoice::new(SR);
        let mut rng = Rng::new(0xC0FFEE);
        v.note_on(f0, vel, p, &mut rng);
        (0..n).map(|_| v.render(p)).collect()
    }

    fn peak(b: &[f32]) -> f32 {
        b.iter().fold(0.0f32, |m, &x| m.max(x.abs()))
    }

    /// Share of the energy living above `cut` Hz. A better brightness metric
    /// than the spectral centroid for instruments whose fundamental dominates.
    fn hf_share(b: &[f32], cut: f32) -> f32 {
        let mag = crate::fft::magnitude_spectrum(b);
        let kcut = (cut * b.len() as f32 / SR) as usize;
        let mut hi = 0.0f64;
        let mut all = 0.0f64;
        for (k, &m) in mag.iter().enumerate().skip(1) {
            let e = (m * m) as f64;
            all += e;
            if k >= kcut {
                hi += e;
            }
        }
        if all <= 0.0 {
            0.0
        } else {
            (hi / all) as f32
        }
    }

    /// What the attack actually does, in numbers. **Run it by hand.**
    ///
    /// ```text
    /// cargo test -p freally-synth --lib piano::tests::probe -- --ignored --nocapture
    /// ```
    ///
    /// ⚠ **A probe, not a gate.** It prints; it asserts almost nothing. Mike's
    /// report is *"a buzzing type of sound instead of hearing a piano strike"*, and
    /// the only way to aim a fix at that is to see the envelope and the brightness
    /// slice by slice.
    #[test]
    #[ignore = "a diagnostic that prints; run by hand"]
    fn probe_the_attack() {
        for &kind in &[
            PianoKind::GrandPiano,
            PianoKind::UprightPiano,
            PianoKind::RhodesEP,
            PianoKind::WurlitzerEP,
        ] {
            let f0 = 261.63;
            let buf = render(kind, f0, 0.85, (SR * 0.6) as usize);
            let slice = (SR * 0.005) as usize;
            println!("\n=== {:?} at {f0} Hz, vel 0.85", kind);

            print!("  peak per 5ms: ");
            for w in 0..24 {
                let from = w * slice;
                let to = ((w + 1) * slice).min(buf.len());
                if from >= buf.len() {
                    break;
                }
                print!("{:.3} ", peak(&buf[from..to]));
            }
            println!();

            // Brightness in 40 ms windows: a hammer strike is bright and gets
            // duller. If this rises or stays flat, there is no strike.
            // ⚠ A power of two: `magnitude_spectrum` panics otherwise, and 2048
            // at 48 kHz is 43 ms — the window this wanted anyway.
            let win = 2048usize;
            print!("  hf>2kHz per 40ms: ");
            for w in 0..8 {
                let from = w * win;
                let to = ((w + 1) * win).min(buf.len());
                if to <= from || to - from < 64 {
                    break;
                }
                print!("{:.3} ", hf_share(&buf[from..to], 2000.0));
            }
            println!();

            // The partial amplitudes the synth actually built, from the spectrum
            // of a 2048-sample window at the onset.
            let mag = crate::fft::magnitude_spectrum(&buf[..2048.min(buf.len())]);
            print!("  partial 1..20: ");
            for n in 1..=20 {
                let k = ((f0 * n as f32) * 2048.0 / SR).round() as usize;
                let m = mag.get(k).copied().unwrap_or(0.0);
                print!(
                    "{:.3} ",
                    m / mag
                        .get(((f0) * 2048.0 / SR).round() as usize)
                        .copied()
                        .unwrap_or(1.0)
                        .max(1e-9)
                );
            }
            println!();

            // ⚠ Zero crossings in the first 30 ms against the last 30 ms. A buzz
            // is a *high* crossing rate that does not settle.
            let thirty = (SR * 0.03) as usize;
            let crossings = |b: &[f32]| {
                b.windows(2)
                    .filter(|p| (p[0] < 0.0) != (p[1] < 0.0))
                    .count()
            };
            let head = crossings(&buf[..thirty.min(buf.len())]);
            let tail = crossings(&buf[buf.len().saturating_sub(thirty)..]);
            println!("  zero crossings, first 30ms {head} vs last 30ms {tail}");

            // The DC of the attack: a squared pickup term parks the onset off zero.
            let mean = |b: &[f32]| b.iter().sum::<f32>() / b.len().max(1) as f32;
            println!(
                "  mean, first 30ms {:+.4} vs whole note {:+.4}",
                mean(&buf[..thirty.min(buf.len())]),
                mean(&buf)
            );
        }
    }

    /// A struck string decays from its own first instant.
    ///
    /// ⛔⛔ **THE FAULT THIS EXISTS FOR: THE ATTACK WAS FLAT, AND IT SHIPPED
    /// TWICE.** Mike, 2026-09-01: *"they start off with a guitar type of sound
    /// instead of the sound you get when you press a key"*; and again on
    /// 2026-09-05: *"it's kind of like a buzzing type of sound instead of hearing a
    /// piano strike."* Measured in 5 ms slices, a grand's first 120 ms read
    /// **0.631 0.636 0.627 0.620** — the second slice LOUDER than the first, and
    /// then a plateau. The cause was `ct60`'s prompt copy at 0.40 of an 8-second
    /// T60, which is a "prompt" decay of 3.2 seconds; the comment above that array
    /// had asked for 0.15 and cited the published coupled-string figures, and the code disagreed with its own
    /// note for two rounds because nothing measured it.
    ///
    /// ⚠ **A ratio, not an absolute level**, so it holds at every velocity and
    /// every kind. And it deliberately does not test *how* percussive — that is
    /// taste, and taste belongs to whoever is listening.
    #[test]
    fn a_struck_note_decays_from_its_first_slice() {
        let slice = (SR * 0.005) as usize;
        for &kind in PianoKind::ALL {
            // Bars ring rather than being struck-and-damped; a celeste's onset is
            // genuinely near-flat, so they are held to the weaker claim only.
            let buf = render(kind, 261.63, 0.85, (SR * 0.25) as usize);
            let first = peak(&buf[..slice]);
            let later = peak(&buf[slice * 20..slice * 21]);
            assert!(
                first > later,
                "{kind:?}: 100 ms in ({later:.3}) is not quieter than the first 5 ms ({first:.3})"
            );
        }
    }

    /// A piano is not a sine wave.
    ///
    /// ⛔⛔ **THE OTHER HALF OF THE SAME FAULT.** A grand at C4 measured **0.005**
    /// of its energy above 2 kHz, falling to 0.000 — and 15 zero crossings in 30 ms,
    /// which at 261.63 Hz is 7.85 cycles of the fundamental and nothing else. The
    /// cause was `partial_damp: 1.3`: partial 10 rang for 60 ms, partial 20 for 24
    /// and partial 30 for 14, so every upper harmonic was gone before the note was
    /// 43 ms old. The standard acoustics text puts the exponent at about 1.0 — T60
    /// proportional to 1/n — which is what it is now.
    ///
    /// ⚠ **Only the struck strings**, because a Rhodes tine really is close to a
    /// sine with a bell on top and a celeste is two partials. Their own timbre
    /// tests cover them.
    #[test]
    fn a_struck_string_carries_upper_partials() {
        for &kind in &[
            PianoKind::GrandPiano,
            PianoKind::UprightPiano,
            PianoKind::HonkyTonk,
        ] {
            let buf = render(kind, 261.63, 0.9, 2048);
            let share = hf_share(&buf, 2000.0);
            assert!(
                share > 0.004,
                "{kind:?}: only {share:.4} of the onset energy is above 2 kHz — \
                 that is a sine, not a struck string"
            );
            // ⚠ And the strike is *brighter than the body*, which is what makes it
            // read as a hammer rather than as a filter sweep.
            let body = hf_share(&buf[1024..], 2000.0);
            assert!(
                share >= body,
                "{kind:?}: the body ({body:.4}) is brighter than the strike ({share:.4})"
            );
        }
    }

    #[test]
    fn every_kind_is_audible_at_every_register() {
        for &k in PianoKind::ALL {
            for &f0 in &[41.2f32, 110.0, 261.63, 880.0, 2093.0] {
                let buf = render(k, f0, 0.8, 24_000);
                let pk = peak(&buf);
                assert!(
                    pk > 0.02,
                    "{} at {} Hz is near-silent (peak {})",
                    k.name(),
                    f0,
                    pk
                );
                assert!(pk <= 1.5, "{} at {} Hz peaked {}", k.name(), f0, pk);
            }
        }
    }

    #[test]
    fn bounded_and_finite_under_extreme_settings() {
        let hot = PianoParams {
            kind: PianoKind::GrandPiano,
            hardness: 1.0,
            decay: 8.0,
            body: 1.0,
            // ⚠ The sharpest knee the clamp allows, so this stays a test of the
            // extremes rather than of the defaults.
            prompt_decay: 0.05,
            damp: 3.0,
            acoustic: false,
            detune: 4.0,
            hammer_noise: 2.0,
            inharmonicity: 4.0,
            release: 0.05,
            sustain_pedal: true,
            repedal: true,
            level: 4.0,
        };
        for &sr in &[44_100.0f32, 48_000.0, 96_000.0, 192_000.0] {
            for &k in PianoKind::ALL {
                for &f0 in &[20.0f32, 27.5, 261.63, 1760.0, 5000.0, 8000.0] {
                    let mut p = hot.clone();
                    p.kind = k;
                    let mut v = PianoVoice::new(sr);
                    let mut rng = Rng::new(1);
                    v.note_on(f0, 1.0, &p, &mut rng);
                    let mut pk = 0.0f32;
                    for i in 0..(sr as usize / 4) {
                        let s = v.render(&p);
                        assert!(
                            s.is_finite(),
                            "{} non-finite at {} Hz / {} Hz sr, sample {}",
                            k.name(),
                            f0,
                            sr,
                            i
                        );
                        pk = pk.max(s.abs());
                    }
                    assert!(
                        pk <= 1.5,
                        "{} at {} Hz / {} sr peaked {}",
                        k.name(),
                        f0,
                        sr,
                        pk
                    );
                }
            }
        }
    }

    #[test]
    fn goes_inactive_after_note_off() {
        for &k in PianoKind::ALL {
            let p = PianoParams {
                kind: k,
                ..Default::default()
            };
            let mut v = PianoVoice::new(SR);
            let mut rng = Rng::new(7);
            v.note_on(220.0, 1.0, &p, &mut rng);
            for _ in 0..(SR as usize / 4) {
                v.render(&p);
            }
            assert!(v.is_active(), "{} died while held", k.name());
            v.note_off();
            let mut n = 0usize;
            while v.is_active() && n < (SR as usize * 4) {
                v.render(&p);
                n += 1;
            }
            assert!(
                !v.is_active(),
                "{} still active {} s after note_off",
                k.name(),
                n as f32 / SR
            );
        }
    }

    #[test]
    fn sustain_pedal_defeats_the_damper() {
        let mut p = PianoParams {
            kind: PianoKind::GrandPiano,
            sustain_pedal: true,
            ..Default::default()
        };
        let mut v = PianoVoice::new(SR);
        let mut rng = Rng::new(11);
        v.note_on(261.63, 1.0, &p, &mut rng);
        for _ in 0..4800 {
            v.render(&p);
        }
        v.note_off();
        // Measure the tail in both cases, well past the damper's own decay.
        let held = peak(&(0..24_000).map(|_| v.render(&p)).collect::<Vec<_>>()[12_000..]);
        p.sustain_pedal = false;
        let damped = peak(&(0..24_000).map(|_| v.render(&p)).collect::<Vec<_>>()[12_000..]);
        assert!(
            damped < held * 0.2,
            "damper did not engage: held {} damped {}",
            held,
            damped
        );
    }

    #[test]
    fn fundamental_is_the_dominant_partial() {
        // Excluded on purpose: the clavinet's tangent strikes so near the end
        // that its fundamental is genuinely weak, and a toy piano's first bar
        // overtone rivals its fundamental. Both are correct, not bugs.
        let kinds = [
            PianoKind::GrandPiano,
            PianoKind::UprightPiano,
            PianoKind::HonkyTonk,
            PianoKind::RhodesEP,
            PianoKind::WurlitzerEP,
            PianoKind::Harpsichord,
            PianoKind::Celeste,
        ];
        const N: usize = 16_384;
        for &k in &kinds {
            for &f0 in &[130.81f32, 261.63, 523.25] {
                // Skip the attack transient, then analyse a power-of-two block.
                let buf = render(k, f0, 0.75, 4096 + N);
                let bin = dominant_bin(&buf[4096..]);
                let hz = bin as f32 * SR / N as f32;
                assert!(
                    (hz - f0).abs() < f0 * 0.06,
                    "{} at {} Hz: dominant partial {} Hz",
                    k.name(),
                    f0,
                    hz
                );
            }
        }
    }

    #[test]
    fn inharmonicity_stretches_the_partials() {
        // The 12th partial of a grand at C4 must land measurably sharp of 12*f0.
        const N: usize = 32_768;
        let f0 = 261.63f32;
        let mut p = PianoParams {
            kind: PianoKind::GrandPiano,
            // Isolate the stretch: no unison beating, no body colouring.
            detune: 0.0,
            body: 0.0,
            ..Default::default()
        };
        let stretched = render_with(&p, f0, 1.0, N);
        p.inharmonicity = 0.0;
        let pure = render_with(&p, f0, 1.0, N);

        let bin_of = |buf: &[f32], target: f32| -> f32 {
            let mag = crate::fft::magnitude_spectrum(buf);
            let centre = (target * N as f32 / SR) as usize;
            let (lo, hi) = (centre.saturating_sub(20), (centre + 20).min(mag.len() - 1));
            let mut best = lo;
            for k in lo..=hi {
                if mag[k] > mag[best] {
                    best = k;
                }
            }
            best as f32 * SR / N as f32
        };
        let n = 12.0;
        let f_str = bin_of(&stretched, n * f0);
        let f_pure = bin_of(&pure, n * f0);
        assert!(
            (f_pure - n * f0).abs() < 6.0,
            "harmonic model should sit on {} Hz, got {}",
            n * f0,
            f_pure
        );
        // B ~= 1e-4 at C4 => partial 12 is sharp by ~0.7%, about 22 Hz.
        assert!(
            f_str > f_pure + 8.0,
            "partial 12 not stretched: {} vs {}",
            f_str,
            f_pure
        );
    }

    #[test]
    fn velocity_changes_timbre_not_just_level() {
        for &k in &[
            PianoKind::GrandPiano,
            PianoKind::UprightPiano,
            PianoKind::RhodesEP,
            PianoKind::WurlitzerEP,
            PianoKind::Celeste,
        ] {
            const N: usize = 8192;
            const F0: f32 = 261.63;
            let soft = render(k, F0, 0.15, N);
            let hard = render(k, F0, 1.0, N);
            // Energy above the second partial: a soft hammer barely excites it,
            // a hard one must excite it several times as strongly.
            let cs = hf_share(&soft, F0 * 2.5);
            let ch = hf_share(&hard, F0 * 2.5);
            assert!(
                ch > cs * 3.0,
                "{}: hard strike not brighter (hf share {} -> {})",
                k.name(),
                cs,
                ch
            );
        }
    }

    #[test]
    fn harpsichord_dynamics_are_nearly_fixed() {
        // Historically accurate: touch barely changes the level of a plucked
        // register. Within ~2 dB across the whole velocity range.
        let soft = peak(&render(PianoKind::Harpsichord, 261.63, 0.1, 12_000));
        let hard = peak(&render(PianoKind::Harpsichord, 261.63, 1.0, 12_000));
        assert!(
            hard < soft * 1.35 && hard > soft * 0.75,
            "harpsichord too velocity sensitive: {} vs {}",
            soft,
            hard
        );
    }

    #[test]
    fn repeated_notes_are_not_identical() {
        let p = PianoParams::default();
        let mut v = PianoVoice::new(SR);
        let mut rng = Rng::new(3);
        v.note_on(261.63, 0.8, &p, &mut rng);
        let a: Vec<f32> = (0..8000).map(|_| v.render(&p)).collect();
        v.note_on(261.63, 0.8, &p, &mut rng);
        let b: Vec<f32> = (0..8000).map(|_| v.render(&p)).collect();
        let diff: f32 = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).sum();
        assert!(
            diff > 1.0,
            "repeated notes are machine-gunned (diff {})",
            diff
        );
    }

    #[test]
    fn note_on_fully_reinitialises_a_stolen_voice() {
        let p = PianoParams::default();
        // Voice A is stolen mid-ring; voice B is fresh. Same rng stream, so the
        // outputs must match exactly if no state carried over.
        let mut a = PianoVoice::new(SR);
        let mut ra = Rng::new(42);
        a.note_on(55.0, 1.0, &p, &mut ra);
        for _ in 0..12_000 {
            a.render(&p);
        }
        let seed = ra.next_u64();
        let mut ra2 = Rng::new(seed);
        a.note_on(440.0, 0.3, &p, &mut ra2);
        let stolen: Vec<f32> = (0..4000).map(|_| a.render(&p)).collect();

        let mut b = PianoVoice::new(SR);
        let mut rb = Rng::new(seed);
        b.note_on(440.0, 0.3, &p, &mut rb);
        let fresh: Vec<f32> = (0..4000).map(|_| b.render(&p)).collect();

        for (i, (x, y)) in stolen.iter().zip(&fresh).enumerate() {
            assert!(
                (x - y).abs() < 1.0e-9,
                "stolen voice carried state at sample {}: {} vs {}",
                i,
                x,
                y
            );
        }
    }

    #[test]
    fn unison_detune_produces_beating() {
        // Two-stage decay / shimmer: the honky-tonk's badly tuned unisons must
        // modulate the envelope far more than a well-tuned grand's.
        let env = |buf: &[f32]| -> f32 {
            let win = 480; // 10 ms
            let mut mins = f32::MAX;
            let mut maxs = 0.0f32;
            for c in buf.chunks(win) {
                let e = peak(c);
                mins = mins.min(e);
                maxs = maxs.max(e);
            }
            if maxs <= 0.0 {
                0.0
            } else {
                (maxs - mins) / maxs
            }
        };
        let honky = render(PianoKind::HonkyTonk, 261.63, 0.8, 48_000);
        let d = env(&honky[9600..]);
        assert!(d > 0.25, "honky-tonk unisons are not beating (depth {})", d);
    }

    #[test]
    fn fortissimo_uses_the_headroom_without_leaning_on_the_clipper() {
        // A full-velocity note should land near unity, and a soft one should be
        // genuinely quiet — i.e. the saturator is a safety net, not the sound.
        for &k in PianoKind::ALL {
            for &f0 in &[41.2f32, 261.63, 2093.0] {
                let loud = peak(&render(k, f0, 1.0, 24_000));
                assert!(
                    (0.4..=1.05).contains(&loud),
                    "{} at {} Hz: fortissimo peak {}",
                    k.name(),
                    f0,
                    loud
                );
            }
        }
        // Excluding the harpsichord, which is deliberately velocity-flat.
        for &k in PianoKind::ALL {
            if k == PianoKind::Harpsichord {
                continue;
            }
            let soft = peak(&render(k, 261.63, 0.25, 24_000));
            let loud = peak(&render(k, 261.63, 1.0, 24_000));
            assert!(
                soft < loud * 0.5,
                "{}: velocity barely changes level ({} vs {})",
                k.name(),
                soft,
                loud
            );
        }
    }

    /// The T60 ceiling used to be `min(25 s, 6.9078/(2e-6*sr))`, which is 25 s
    /// at 44.1 kHz but only 18 s at 192 kHz — the same bass note decayed 6 dB
    /// further in six seconds purely because the session rate changed. The
    /// ceiling now clears 30 s at every supported rate, so the tail matches.
    #[test]
    fn decay_does_not_depend_on_the_sample_rate() {
        let p = PianoParams::default();
        for &f0 in &[27.5f32, 55.0, 110.0] {
            let tail = |sr: f32| -> f32 {
                let mut v = PianoVoice::new(sr);
                let mut rng = Rng::new(9);
                v.note_on(f0, 1.0, &p, &mut rng);
                let (n, from) = ((sr * 6.0) as usize, (sr * 5.5) as usize);
                let mut pk = 0.0f32;
                for i in 0..n {
                    let s = v.render(&p).abs();
                    if i >= from {
                        pk = pk.max(s);
                    }
                }
                pk
            };
            let a = tail(44_100.0);
            for &sr in &[96_000.0f32, 192_000.0] {
                let b = tail(sr);
                let db = 20.0 * (b / a.max(1.0e-9)).max(1.0e-9).log10();
                assert!(
                    db.abs() < 3.0,
                    "{} Hz tail moved {:.1} dB going from 44.1 kHz to {} Hz ({} vs {})",
                    f0,
                    db,
                    sr,
                    a,
                    b
                );
            }
        }
    }

    /// `level` is a live output gain, so it must not feed the follower that
    /// retires silent voices. Automating it to zero for a second (a fade, a
    /// muted channel) used to retire every held note permanently.
    #[test]
    fn output_level_automation_does_not_kill_a_held_note() {
        let mut p = PianoParams::default();
        let mut v = PianoVoice::new(SR);
        let mut rng = Rng::new(1);
        v.note_on(110.0, 1.0, &p, &mut rng);
        for _ in 0..4800 {
            v.render(&p);
        }
        p.level = 0.0;
        for _ in 0..(SR as usize) {
            assert_eq!(v.render(&p), 0.0, "level 0 should be silent");
        }
        p.level = 1.0;
        let after = peak(&(0..12_000).map(|_| v.render(&p)).collect::<Vec<_>>());
        assert!(
            v.is_active() && after > 0.01,
            "a second of silent output retired a ringing note (active {}, peak {})",
            v.is_active(),
            after
        );
    }

    /// Bottom-octave tuning. See the module's "Known limitation": the shared
    /// two-pole `Mode` quantises its `cos(w)` coefficient in f32, so accuracy
    /// degrades as `f/sr` shrinks. 44.1/48 kHz are inside a cent; 96 kHz is
    /// inside ten. 192 kHz is *not* covered here because it cannot pass —
    /// A0 lands ~30 cents sharp and the fix belongs in `resonator.rs`.
    #[test]
    fn bottom_octave_is_in_tune() {
        let p = PianoParams {
            kind: PianoKind::GrandPiano,
            detune: 0.0,
            body: 0.0,
            hammer_noise: 0.0,
            ..Default::default()
        };
        const N: usize = 1 << 19;
        for &sr in &[44_100.0f32, 48_000.0, 96_000.0] {
            for &f0 in &[27.5f32, 32.7, 41.2, 55.0] {
                let mut v = PianoVoice::new(sr);
                let mut rng = Rng::new(31);
                v.note_on(f0, 1.0, &p, &mut rng);
                let buf: Vec<f32> = (0..N).map(|_| v.render(&p)).collect();
                let mag = crate::fft::magnitude_spectrum(&buf);
                // Search a +-25 % window around f0 so we track the fundamental
                // and not a neighbouring partial.
                let bin = |f: f32| (f * N as f32 / sr) as usize;
                let (lo, hi) = (bin(f0 * 0.75).max(1), bin(f0 * 1.25).min(mag.len() - 1));
                let mut best = lo;
                for k in lo..=hi {
                    if mag[k] > mag[best] {
                        best = k;
                    }
                }
                let hz = best as f32 * sr / N as f32;
                let cents = 1200.0 * (hz / f0).log2();
                assert!(
                    cents.abs() < 12.0,
                    "{} Hz at {} Hz sr is {:.1} cents out ({} Hz)",
                    f0,
                    sr,
                    cents,
                    hz
                );
            }
        }
    }

    /// Randomised sweep of every parameter well outside its documented range,
    /// every kind, every pitch and six sample rates including the clamp
    /// extremes. Nothing may go non-finite or leave the saturator's ceiling.
    #[test]
    fn fuzzed_parameters_stay_bounded_and_finite() {
        let mut rng = Rng::new(0xDEAD_BEEF);
        for &sr in &[
            44_100.0f32,
            48_000.0,
            96_000.0,
            192_000.0,
            8_000.0,
            384_000.0,
        ] {
            let mut v = PianoVoice::new(sr);
            for trial in 0..250 {
                let k = PianoKind::ALL[rng.below(PianoKind::ALL.len())];
                let p = PianoParams {
                    kind: k,
                    hardness: rng.range(-1.0, 2.0),
                    decay: rng.range(-1.0, 20.0),
                    body: rng.range(-1.0, 2.0),
                    // ⚠ Out of range on purpose, like everything else here: the
                    // clamp in `note_on` is what this proves.
                    prompt_decay: rng.range(-1.0, 8.0),
                    damp: rng.range(-1.0, 8.0),
                    acoustic: rng.chance(0.5),
                    detune: rng.range(-1.0, 8.0),
                    hammer_noise: rng.range(-1.0, 4.0),
                    inharmonicity: rng.range(-1.0, 8.0),
                    release: rng.range(-1.0, 20.0),
                    sustain_pedal: rng.chance(0.5),
                    level: rng.range(-1.0, 8.0),
                    repedal: rng.chance(0.5),
                };
                let f0 = rng.range(15.0, 9000.0);
                let vel = rng.range(-0.2, 1.2);
                let mut seed = Rng::new(trial as u64);
                v.note_on(f0, vel, &p, &mut seed);
                for i in 0..(sr as usize / 40) {
                    let s = v.render(&p);
                    assert!(
                        s.is_finite() && s.abs() <= 1.5,
                        "sr {} {} f0 {} vel {} trial {} sample {} -> {}",
                        sr,
                        k.name(),
                        f0,
                        vel,
                        trial,
                        i,
                        s
                    );
                }
            }
        }
    }

    /// A NaN or infinity arriving from the host — on any parameter, on the
    /// note frequency, or on the velocity — must not produce a non-finite
    /// sample, and must not escape the saturator's ceiling.
    #[test]
    fn non_finite_inputs_cannot_escape() {
        let bad = [f32::NAN, f32::INFINITY, -f32::INFINITY, -1.0e30, 0.0];
        for &b in &bad {
            for slot in 0..8 {
                let mut p = PianoParams::default();
                match slot {
                    0 => p.hardness = b,
                    1 => p.decay = b,
                    2 => p.body = b,
                    3 => p.detune = b,
                    4 => p.hammer_noise = b,
                    5 => p.inharmonicity = b,
                    6 => p.release = b,
                    _ => p.level = b,
                }
                let mut v = PianoVoice::new(SR);
                let mut rng = Rng::new(1);
                v.note_on(261.63, 0.9, &p, &mut rng);
                for i in 0..4000 {
                    let s = v.render(&p);
                    assert!(
                        s.is_finite() && s.abs() <= 1.5,
                        "slot {} = {} -> {} at {}",
                        slot,
                        b,
                        s,
                        i
                    );
                }
            }
            let p = PianoParams::default();
            let mut v = PianoVoice::new(SR);
            let mut rng = Rng::new(2);
            v.note_on(b, 0.9, &p, &mut rng);
            for _ in 0..4000 {
                assert!(v.render(&p).is_finite(), "freq {}", b);
            }
            v.note_on(440.0, b, &p, &mut rng);
            for _ in 0..4000 {
                assert!(v.render(&p).is_finite(), "vel {}", b);
            }
        }
    }

    /// A NaN on the live output gain must mute the note, not destroy it — the
    /// old code reset the whole voice on any non-finite output sample, so one
    /// bad automation value permanently killed everything that was ringing.
    #[test]
    fn nan_output_level_mutes_without_destroying_the_note() {
        let mut p = PianoParams::default();
        let mut v = PianoVoice::new(SR);
        let mut rng = Rng::new(1);
        v.note_on(220.0, 1.0, &p, &mut rng);
        for _ in 0..2400 {
            v.render(&p);
        }
        p.level = f32::NAN;
        for _ in 0..2400 {
            assert_eq!(v.render(&p), 0.0);
        }
        p.level = 1.0;
        assert!(peak(&(0..8000).map(|_| v.render(&p)).collect::<Vec<_>>()) > 0.01);
    }

    #[test]
    fn kind_metadata_is_complete() {
        assert_eq!(PianoKind::ALL.len(), 9);
        for (i, k) in PianoKind::ALL.iter().enumerate() {
            assert_eq!(k.index(), i);
            assert!(!k.name().is_empty());
        }
    }

    #[test]
    fn params_roundtrip_json() {
        let p = PianoParams {
            kind: PianoKind::RhodesEP,
            ..Default::default()
        };
        let s = serde_json::to_string(&p).unwrap();
        let back: PianoParams = serde_json::from_str(&s).unwrap();
        assert_eq!(back.kind, PianoKind::RhodesEP);
    }

    // -----------------------------------------------------------------------
    // The measured acoustic voice (`PianoParams::acoustic`)
    // -----------------------------------------------------------------------

    const HAMMERED: [PianoKind; 3] = [
        PianoKind::GrandPiano,
        PianoKind::UprightPiano,
        PianoKind::HonkyTonk,
    ];

    fn acoustic(kind: PianoKind) -> PianoParams {
        PianoParams {
            kind,
            acoustic: true,
            ..Default::default()
        }
    }

    /// Std/mean of the 0.5 ms RMS between 0.1 s and 0.4 s: high when a
    /// waveform's energy is bunched into a narrow pulse every period.
    fn pulse_index(b: &[f32]) -> f32 {
        let w = (SR * 0.0005) as usize;
        let r: Vec<f32> = b[(SR * 0.1) as usize..(SR * 0.4) as usize]
            .chunks(w)
            .map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt())
            .collect();
        let mean = r.iter().sum::<f32>() / r.len() as f32;
        let var = r.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / r.len() as f32;
        var.sqrt() / mean.max(1.0e-9)
    }

    /// ⛔ **The flag is opt-in, and it is inert on every kind it is not for.**
    /// Pale Hymnal and Parallax build on this voice; an electric piano or a
    /// harpsichord asked for `acoustic` must still be exactly the classic voice.
    #[test]
    fn the_acoustic_flag_leaves_every_other_kind_bit_identical() {
        for &k in PianoKind::ALL {
            if HAMMERED.contains(&k) {
                continue;
            }
            let classic = render(k, 261.63, 0.8, 9_000);
            let flagged = render_with(&acoustic(k), 261.63, 0.8, 9_000);
            assert!(
                classic
                    .iter()
                    .zip(&flagged)
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "{k:?} changed when `acoustic` was set"
            );
        }
    }

    /// ⛔⛔ **THE BUZZ, AS A NUMBER.** The share of the first 85 ms's energy
    /// above one and a half times the fundamental, mezzo-forte. Measured the same
    /// way: the recorded grand reads 0.025 at C6 and 0.17 at C5; the classic
    /// voice read 0.51 at C6, 0.44 at C7 and 0.70 at C5 — its 2nd and 3rd
    /// partials 2–4 dB under the fundamental, where the recording has them 12 and
    /// 34 dB under.
    #[test]
    fn an_acoustic_treble_note_is_not_a_buzz() {
        for &k in &HAMMERED {
            for &(f0, most) in &[(523.25f32, 0.45f32), (1046.5, 0.1), (2093.0, 0.1)] {
                let buf = render_with(&acoustic(k), f0, 0.55, 4096);
                let share = hf_share(&buf, 1.5 * f0);
                assert!(
                    share < most,
                    "{k:?} at {f0} Hz: {share:.3} of the onset energy is above the \
                     fundamental (at most {most})"
                );
            }
        }
    }

    /// ⛔⛔ **THE BUZZ FADES** — Mike, 2026-10-12: *"the buzzing sound that the
    /// 'Grand Piano' starts with (and other pianos) needs to fade out, not keep
    /// that buzzing sound throughout the entire waveform … it should not be
    /// buzzing loudly like that throughout the entire note"*. The share of a
    /// firm note's energy above 1 kHz, in 85 ms windows: under the old decay
    /// law it never fell — the grand's C5 read 0.50 at the strike and 0.45 two
    /// seconds on, the honky-tonk's 0.33 and then 0.40. A struck string sheds
    /// its upper partials first, so by two seconds the band must hold a fifth
    /// of what the strike did, and by one second half.
    #[test]
    fn the_acoustic_buzz_fades_over_the_note() {
        let share_at = |buf: &[f32], t: f32| {
            let at = (t * SR) as usize;
            hf_share(&buf[at..at + 4096], 1000.0)
        };
        for &k in &HAMMERED {
            for &f0 in &[261.63f32, 523.25] {
                let buf = render_with(&acoustic(k), f0, 0.9, (SR * 2.2) as usize);
                let strike = share_at(&buf, 0.0);
                let (one, two) = (share_at(&buf, 1.0), share_at(&buf, 2.0));
                assert!(
                    one < 0.5 * strike && two < 0.2 * strike,
                    "{k:?} at {f0} Hz: the share above 1 kHz went {strike:.3} -> {one:.3} at                      1 s -> {two:.3} at 2 s; the buzz has to fade"
                );
            }
        }
    }

    /// A struck note is still a struck note: a hard blow puts real energy above
    /// 2 kHz, and far more of it than a soft one — the recorded grand's C4 goes
    /// from 0.0003 of its onset energy there at p to 0.035 at ff.
    #[test]
    fn the_acoustic_hammer_brightens_with_velocity() {
        for &k in &HAMMERED {
            let soft = render_with(&acoustic(k), 261.63, 0.2, 8192);
            let hard = render_with(&acoustic(k), 261.63, 1.0, 8192);
            let (cs, ch) = (hf_share(&soft, 2000.0), hf_share(&hard, 2000.0));
            assert!(
                ch > cs * 10.0 && ch > 0.004,
                "{k:?}: hard strike not brighter (share above 2 kHz {cs:.4} -> {ch:.4})"
            );
        }
    }

    /// VCSL's grands put partial 12 at C4 ~40 cents sharp of 12 f0
    /// (B ≈ 3.3e-4); the classic voice's sat ~13 cents sharp.
    #[test]
    fn acoustic_inharmonicity_is_the_measured_figure() {
        const N: usize = 32_768;
        let f0 = 261.63f32;
        let p = PianoParams {
            detune: 0.0,
            body: 0.0,
            hammer_noise: 0.0,
            hardness: 1.0,
            ..acoustic(PianoKind::GrandPiano)
        };
        let buf = render_with(&p, f0, 1.0, N);
        let mag = crate::fft::magnitude_spectrum(&buf);
        let bin = |f: f32| (f * N as f32 / SR) as usize;
        let (lo, hi) = (bin(12.0 * f0 * 0.995), bin(12.0 * f0 * 1.06));
        let mut best = lo;
        for k in lo..=hi {
            if mag[k] > mag[best] {
                best = k;
            }
        }
        let cents = 1200.0 * (best as f32 * SR / N as f32 / (12.0 * f0)).log2();
        assert!(
            (28.0..55.0).contains(&cents),
            "partial 12 is {cents:.1} cents from 12 f0; VCSL's grands are ~40"
        );
    }

    /// ⛔ **A struck note is not a pulse train.** In phase, a run of level
    /// partials sums to one narrow spike per period. On this index (a pure sine
    /// reads 0.48) the classic voice reads 0.80–0.87 at C2 and 0.65–0.70 at C4,
    /// every strike; VCSL's grands read 0.49–0.60 and 0.48–0.59, its uprights
    /// 0.64–0.75 and 0.45–0.59. ⚠ Averaged over eight strikes, because
    /// the phases carry a little jitter per strike.
    #[test]
    fn an_acoustic_note_is_not_a_pulse_train() {
        for &k in &HAMMERED {
            for &(f0, most) in &[(65.41f32, 0.66f32), (261.63, 0.6)] {
                let mut sum = 0.0f32;
                for seed in 0..8u64 {
                    let p = acoustic(k);
                    let mut v = PianoVoice::new(SR);
                    v.note_on(f0, 0.55, &p, &mut Rng::new(0x5EED + seed));
                    let buf: Vec<f32> = (0..(SR * 0.5) as usize).map(|_| v.render(&p)).collect();
                    sum += pulse_index(&buf);
                }
                let pi = sum / 8.0;
                assert!(pi < most, "{k:?} at {f0} Hz: pulse index {pi:.2}");
            }
        }
    }

    /// The hammer takes milliseconds to deliver its blow and the board longer
    /// to answer it: the recorded notes are 15–30 dB down in their first 2 ms.
    #[test]
    fn an_acoustic_note_rises_instead_of_clicking() {
        for &k in &HAMMERED {
            for &f0 in &[65.41f32, 261.63, 1046.5] {
                let buf = render_with(&acoustic(k), f0, 0.9, (SR * 0.05) as usize);
                let first = peak(&buf[..(SR * 0.0005) as usize]);
                let body = peak(&buf[(SR * 0.01) as usize..(SR * 0.03) as usize]);
                assert!(
                    first < body * 0.35,
                    "{k:?} at {f0} Hz starts at {first:.3} against {body:.3} — a click"
                );
            }
        }
    }

    /// ⛔ **The saturator is a safety net, not the sound** — the same promise the
    /// classic voice makes, held across the keyboard at a forte-fortissimo blow.
    #[test]
    fn acoustic_fortissimo_stays_off_the_clipper() {
        for &k in &HAMMERED {
            let mut f0 = 27.5f32;
            while f0 < 4200.0 {
                let loud = peak(&render_with(&acoustic(k), f0, 0.95, 24_000));
                assert!(
                    (0.15..=0.8).contains(&loud),
                    "{k:?} at {f0:.1} Hz: forte-fortissimo peak {loud:.3}"
                );
                f0 *= 1.5;
            }
            let soft = peak(&render_with(&acoustic(k), 261.63, 0.25, 24_000));
            let loud = peak(&render_with(&acoustic(k), 261.63, 1.0, 24_000));
            assert!(soft < loud * 0.5, "{k:?}: velocity barely changes level");
        }
    }

    /// The classic voice's lifecycle guarantees, held by the acoustic one:
    /// dampers retire it, a stolen voice carries nothing over, and its tail does
    /// not depend on the session's sample rate.
    #[test]
    fn the_acoustic_voice_keeps_the_classic_guarantees() {
        for &k in &HAMMERED {
            let p = acoustic(k);
            let mut v = PianoVoice::new(SR);
            let mut rng = Rng::new(7);
            v.note_on(220.0, 1.0, &p, &mut rng);
            for _ in 0..(SR as usize / 4) {
                v.render(&p);
            }
            assert!(v.is_active(), "{k:?} died while held");
            v.note_off();
            let mut n = 0usize;
            while v.is_active() && n < (SR as usize * 4) {
                v.render(&p);
                n += 1;
            }
            assert!(!v.is_active(), "{k:?} still active 4 s after note_off");

            // Stolen mid-ring, then re-struck: identical to a fresh voice.
            let mut a = PianoVoice::new(SR);
            let mut ra = Rng::new(42);
            a.note_on(55.0, 1.0, &p, &mut ra);
            for _ in 0..12_000 {
                a.render(&p);
            }
            let seed = ra.next_u64();
            a.note_on(440.0, 0.3, &p, &mut Rng::new(seed));
            let stolen: Vec<f32> = (0..4000).map(|_| a.render(&p)).collect();
            let mut b = PianoVoice::new(SR);
            b.note_on(440.0, 0.3, &p, &mut Rng::new(seed));
            let fresh: Vec<f32> = (0..4000).map(|_| b.render(&p)).collect();
            assert!(
                stolen
                    .iter()
                    .zip(&fresh)
                    .all(|(x, y)| (x - y).abs() < 1.0e-9),
                "{k:?}: a stolen voice carried state"
            );
        }
        // ⚠ **The tail's RMS, not its peak** (2026-10-12). Once the upper
        // partials stopped carrying the tail, a few beating low partials were
        // left, and the peak of a beating sum jumps with where the beats fall:
        // A1 at 96 kHz read 3.5 dB off by peak and 0.02 dB off by RMS. The old
        // law's peaks wandered 1.6 dB for the same reason. Energy is what has to
        // be independent of the rate.
        for &f0 in &[27.5f32, 55.0, 110.0] {
            let p = acoustic(PianoKind::GrandPiano);
            let tail = |sr: f32| -> f32 {
                let mut v = PianoVoice::new(sr);
                let mut rng = Rng::new(9);
                v.note_on(f0, 1.0, &p, &mut rng);
                let (n, from) = ((sr * 6.0) as usize, (sr * 5.5) as usize);
                let (mut energy, mut count) = (0.0f64, 0usize);
                for i in 0..n {
                    let s = v.render(&p);
                    if i >= from {
                        energy += f64::from(s * s);
                        count += 1;
                    }
                }
                (energy / count.max(1) as f64).sqrt() as f32
            };
            let a = tail(44_100.0);
            for &sr in &[96_000.0f32, 192_000.0] {
                let db = 20.0 * (tail(sr) / a.max(1.0e-9)).max(1.0e-9).log10();
                assert!(db.abs() < 3.0, "{f0} Hz tail moved {db:.1} dB at {sr} Hz");
            }
        }
    }
}
