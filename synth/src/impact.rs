//! Cinematic impacts: trailer booms, braams, slams, risers and doomsday hits.
//!
//! # Why this module exists
//!
//! A "big" impact is never one sound. Every trailer hit that reads as expensive
//! is a *stack* of independently-shaped layers that happen to land at the same
//! millisecond, and the reason cheap synthetic impacts sound cheap is almost
//! always that one of those layers is missing. This module builds every Kind out
//! of the same five named layers so the anatomy is explicit and rebalanceable:
//!
//! 1. **SUB** — a sine with a fast downward pitch sweep (roughly 60-100 Hz down
//!    to 26-44 Hz over 200-600 ms) and a long decay. This is the layer people
//!    *feel*; it is what makes a hit read as expensive on any system. It is
//!    implemented as an exact one-pole approach to the target frequency, so the
//!    glide has the same shape as a real membrane relaxing its tension.
//! 2. **BODY / PUNCH** — a small bank of inharmonic resonators in the 70-250 Hz
//!    region with a fast decay and an optional downward pitch drop. This is the
//!    "thump" that gives the hit a size and a material.
//! 3. **TRANSIENT** — a high-passed noise crack plus a low-passed air burst,
//!    both a few tens of milliseconds long. Defines the *moment* of impact; the
//!    ear localises the event almost entirely from this layer.
//! 4. **TAIL** — a four-line feedback delay network with per-line damping,
//!    giving a long, dark, diffuse decay of up to several seconds. A hit with no
//!    tail sounds like it happened in a cupboard.
//! 5. **METAL / CHARACTER** — inharmonic modal banks (steel, anvil, bell,
//!    glass), granular debris clouds, brass clusters, noise sweeps and
//!    stochastic rumble. This is where a Kind gets its identity.
//!
//! # The parts that need real modelling
//!
//! * **Braam.** The famous *Inception* brass cluster is a stack of detuned
//!   sawtooth voices in a very low register (root + fifth + octave, ~50-90 Hz),
//!   driven hard into saturation, with a lowpass opening slowly from a few
//!   hundred Hz to several kHz and a slight *upward* pitch swell as the players
//!   lean into the note. The saws are PolyBLEP-corrected so the cluster does not
//!   alias into a fizz.
//! * **Taiko.** A real 800 mm nagado-daiko head is an ideal membrane: partials
//!   at the Bessel ratios 1.000, 1.593, 2.135, 2.295, 2.653 relative to the
//!   (0,1) mode, plus a large downward pitch drop as the struck head relaxes,
//!   sitting inside a deep wooden shell.
//! * **Reverse impact.** A *true* reverse is the time-reversal of a rendered
//!   hit, which needs the whole hit in a buffer before the first output sample —
//!   i.e. lookahead this streaming voice does not have. What is synthesised
//!   instead is the perceptual signature of one: an exponentially *rising*
//!   envelope (the exact mirror of an exponential decay) on a bed whose
//!   bandpass opens upward, terminating precisely on the transient.
//! * **Whoosh / riser.** Bandpassed noise whose centre frequency traces an arc
//!   up and back down (whoosh) or climbs monotonically with a rising tonal
//!   component (riser), swelling into the hit. These Kinds delay the impact
//!   layers by a run-up time so the hit lands at the end of the gesture.
//! * **Thunder.** A bright crack followed by a rumble whose gain is a smoothed
//!   random walk, not a clean exponential. Regular decay reads as a synth pad;
//!   irregular reads as weather.
//! * **Granular collapse / glass.** A scheduler sprays short inharmonic grains
//!   with randomised frequency, decay and level, thinning out over time as the
//!   debris settles.
//! * **Saturation.** Slams and doomsday hits are *nonlinear*. A clean impact
//!   sounds weak no matter how loud it is, so the whole dry core passes through
//!   a cubic soft-clipper with per-Kind drive before it feeds the tail.
//!
//! # Safety and gain staging
//!
//! Five layers stacking at full velocity is exactly where an impact engine
//! explodes, so the signal chain ends in a soft limiter with unity slope below
//! 0.85 and a hard asymptote at 1.35 — the output is mathematically bounded
//! below the required 1.5 for *any* finite input, including every parameter at
//! its maximum. Partials above Nyquist are skipped rather than clamped, every
//! decay/ratio is guarded, and a non-finite sample (which should be impossible)
//! zeroes the output and frees the voice.
//!
//! These are one-shots: `note_off` deliberately does **not** cut them. Tails run
//! up to 8 seconds, which is the hard maximum life — `is_active` returns false
//! no later than 8 s after `note_on`, and earlier once the voice has been
//! inaudible for 100 ms. That inaudibility is judged *before* the output gain,
//! so how long a hit rings never depends on how loud it is set.
//!
//! # Sample-rate independence
//!
//! Every envelope, glide and scheduler is written in seconds and converted at
//! `note_on`, and the noise layers carry an explicit `SR_REF` correction —
//! white noise through a filter with a fixed bandwidth *in Hz* otherwise loses
//! 3 dB per doubling of the rate, which would make a whoosh and a thunder
//! rumble 5 dB quieter at 192 kHz than at 44.1 kHz. A hit is bit-comparable in
//! shape and level across the whole supported range.
//!
//! # Run-ups
//!
//! Kinds with a `pre` time mute their impact layers until the hit. The
//! control-rate envelopes that shape the strike — the body's pitch drop, the
//! braam's opening filter and pitch swell — are gated on the same instant, so
//! the run-up cannot burn them off before anyone hears them.

use crate::resonator::{Biquad, DelayLine, Mode, OnePole};
use crate::rng::Rng;
use core::f32::consts::PI;

const MAX_BODY: usize = 8;
const MAX_METAL: usize = 12;
const MAX_GRAINS: usize = 32;
/// Voices in the brass cluster: root x3, fifth x2, octave x2, plus two an
/// octave down for weight. A real braam is a whole section, not a unison pair.
const BRAAM_N: usize = 9;
const FDN_N: usize = 4;
/// Samples between control-rate updates (filter retunes, drive, sweeps).
/// 16 samples is 0.33 ms at 48 kHz — inaudibly fine, and keeps `powf` and
/// biquad coefficient maths off the per-sample path.
const CTL_DIV: u32 = 16;
/// Reference pitch: MIDI 36 (C2) plays every Kind at its nominal size.
const REF_HZ: f32 = 65.4064;
/// Rate the noise layers are voiced against. White noise has a *flat* power
/// spectral density, so its total power is spread over 0..sr/2: a filter that
/// keeps a fixed bandwidth **in Hz** therefore passes power proportional to
/// `bandwidth / (sr/2)`, and every narrowband noise layer would quietly lose
/// 3 dB per doubling of the sample rate. Levels are normalised back to this
/// rate so a whoosh, an air burst and a thunder rumble sound identical at
/// 44.1 kHz and at 192 kHz.
const SR_REF: f32 = 48_000.0;
/// Hard ceiling of the output limiter. Below the required 1.5 with margin.
const CEIL: f32 = 1.35;
/// Limiter knee: everything below this passes through untouched.
const KNEE: f32 = 0.85;
/// Absolute maximum voice lifetime in seconds.
const MAX_LIFE: f32 = 8.0;

// ---------------------------------------------------------------------------
// Partial ratio tables
// ---------------------------------------------------------------------------

/// Ideal circular membrane: `j_mn / j_01`. A taiko head is this and nothing
/// else, and it is the reason a drum does not sound like an organ pipe.
const MEMBRANE: [f32; 7] = [1.0, 1.593, 2.135, 2.295, 2.653, 2.917, 3.155];

/// A short, heavily damped low thud with no strong material signature — the
/// generic "punch" body of a kick-like layer.
const THUD: [f32; 4] = [1.0, 1.62, 2.31, 3.05];

/// Struck hardwood: closely spaced, fast-decaying flexural modes.
const WOOD: [f32; 5] = [1.0, 1.41, 2.13, 2.71, 3.40];

/// Concrete / masonry. Dense, lossy and strongly inharmonic; the partials sit
/// close together and die almost immediately, which is what makes a slab read
/// as heavy rather than as a drum.
const CONCRETE: [f32; 6] = [1.0, 1.27, 1.83, 2.44, 3.11, 4.02];

/// A struck steel plate. Wide, stretched inharmonic spacing with a long ring.
const STEEL: [f32; 10] = [1.0, 1.72, 2.41, 3.16, 4.11, 5.09, 6.31, 7.44, 8.92, 10.7];

/// A blacksmith's anvil: a thick, stiff steel block whose partials are pushed
/// further apart than a plate's by its stiffness.
const ANVIL: [f32; 9] = [1.0, 2.03, 2.77, 3.61, 4.55, 5.93, 7.21, 8.86, 11.4];

/// A tuned church bell: hum, prime, minor tierce, quint, nominal and upper
/// partials. The 1.19 minor third is what makes a bell sound like a bell.
const BELL: [f32; 8] = [0.5, 1.0, 1.19, 1.56, 2.0, 2.61, 3.35, 4.25];

/// Thin glass panel: very stretched, very bright, almost no low content.
const GLASS: [f32; 9] = [1.0, 2.32, 3.71, 5.13, 6.88, 8.40, 10.1, 12.3, 14.9];

/// Log-spaced multipliers a debris grain can land on. Deliberately inharmonic
/// so a dense cloud never fuses into a pitch.
const DEBRIS: [f32; 16] = [
    0.43, 0.61, 0.78, 1.0, 1.27, 1.61, 2.03, 2.47, 3.11, 3.79, 4.62, 5.53, 6.71, 8.13, 9.72, 11.6,
];

/// Brass-cluster intervals as frequency ratios, with their relative weights:
/// two octaves below-root for weight, three roots, two fifths, two octaves.
const BRAAM_INTERVALS: [(f32, f32); BRAAM_N] = [
    (0.5, 0.85),
    (0.5, 0.70),
    (1.0, 1.00),
    (1.0, 0.95),
    (1.0, 0.90),
    (1.5, 0.70),
    (1.5, 0.62),
    (2.0, 0.48),
    (3.0, 0.26),
];

/// FDN line lengths in milliseconds. Mutually prime-ish so the modal density of
/// the tail stays high and no flutter echo forms.
const FDN_MS: [f32; FDN_N] = [23.7, 30.9, 41.3, 53.7];

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

/// Sanitise a user parameter: NaN/Inf fall back to `def`.
#[inline]
fn san(x: f32, lo: f32, hi: f32, def: f32) -> f32 {
    if x.is_finite() {
        x.clamp(lo, hi)
    } else {
        def
    }
}

/// Sanitise a live layer level read on the audio thread.
#[inline]
fn lv(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(0.0, 4.0)
    } else {
        0.0
    }
}

/// Per-sample multiplier giving a 60 dB decay over `t60` seconds.
#[inline]
fn t60_k(t60: f32, sr: f32) -> f32 {
    (-6.9078 / (t60.max(0.001) * sr.max(1.0))).exp()
}

/// One-pole coefficient that reaches 1 - 1/e of the way to target in `tau`
/// seconds, evaluated every `step` samples.
#[inline]
fn tau_k(tau: f32, sr: f32, step: f32) -> f32 {
    1.0 - (-step / (tau.max(1.0e-4) * sr.max(1.0))).exp()
}

/// PolyBLEP residual for a naive sawtooth — removes the worst of the aliasing
/// from the braam cluster, which lives low enough that a raw saw would fizz.
#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if dt <= 0.0 || dt >= 0.5 {
        return 0.0;
    }
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Cubic soft-clipper. `g` is the pre-gain, `mk` the makeup; both are derived
/// from the drive control at control rate. Output magnitude is bounded by
/// `(2/3) * mk` for any finite input, so the stage can never run away.
#[inline]
fn saturate(x: f32, g: f32, mk: f32) -> f32 {
    let a = (x * g).clamp(-1.0, 1.0);
    (a - a * a * a * (1.0 / 3.0)) * mk
}

/// Soft limiter: identity below `KNEE`, then a hyperbolic knee that is
/// continuous in value *and* slope and asymptotes to `CEIL` without ever
/// reaching it. This is what guarantees the output bound.
#[inline]
fn limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= KNEE {
        return x;
    }
    let k = CEIL - KNEE;
    let y = KNEE + k * (1.0 - k / (k + (a - KNEE)));
    if x < 0.0 {
        -y
    } else {
        y
    }
}

// ---------------------------------------------------------------------------
// Recipes
// ---------------------------------------------------------------------------

/// Trajectory of the pre-impact noise sweep.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sweep {
    /// Centre frequency arcs up and back down: a passing whoosh.
    Arc,
    /// Centre frequency climbs monotonically, with a rising tonal component.
    Up,
    /// Exponentially rising envelope with an opening filter: a reverse.
    Swell,
}

/// The complete per-Kind layer description. Every field is a *nominal* value;
/// `ImpactParams` scales them and per-hit randomisation perturbs them.
#[derive(Clone, Copy)]
struct Recipe {
    /// Run-up before the impact lands, in seconds (whoosh / riser / reverse).
    pre: f32,
    /// Nominal life after the hit, in seconds, before the `length` scaling.
    life: f32,

    sub: f32,
    /// Sub sweep start / end frequency in Hz at the reference pitch.
    sub_hi: f32,
    sub_lo: f32,
    /// Time constant of the sweep; the audible glide lasts roughly `3 * tau`.
    sub_tau: f32,
    sub_t60: f32,

    body: f32,
    body_hz: f32,
    body_ratios: &'static [f32],
    body_t60: f32,
    /// Fractional upward pitch offset at the moment of impact, relaxing to 1.
    body_drop: f32,

    trans: f32,
    /// Corner of the transient's highpass — the "hardness" of the crack.
    trans_hz: f32,
    trans_t60: f32,

    tail: f32,
    tail_t60: f32,
    /// Damping corner inside the FDN loop. Lower is darker and more distant.
    tail_damp: f32,

    metal: f32,
    metal_hz: f32,
    metal_ratios: &'static [f32],
    metal_t60: f32,

    braam: f32,
    braam_hz: f32,
    braam_t60: f32,

    sweep: f32,
    sweep_mode: Sweep,

    grain: f32,
    grain_hz: f32,
    grain_dur: f32,
    /// Grains per second at the moment of impact, thinning exponentially.
    grain_rate: f32,

    rumble: f32,
    rumble_t60: f32,

    /// Nominal saturation amount, 0..1. `ImpactParams::drive` scales it.
    drive: f32,
    /// Per-Kind output normalisation, tuned so a velocity-1.0 hit with default
    /// parameters peaks just under the limiter knee.
    out: f32,
}

/// Neutral recipe: every layer silent. Kinds switch on only what they use.
const BASE: Recipe = Recipe {
    pre: 0.0,
    life: 4.0,
    sub: 0.0,
    sub_hi: 78.0,
    sub_lo: 36.0,
    sub_tau: 0.15,
    sub_t60: 2.0,
    body: 0.0,
    body_hz: 110.0,
    body_ratios: &THUD,
    body_t60: 0.3,
    body_drop: 0.2,
    trans: 0.0,
    trans_hz: 2000.0,
    trans_t60: 0.04,
    tail: 0.0,
    tail_t60: 2.5,
    tail_damp: 2000.0,
    metal: 0.0,
    metal_hz: 320.0,
    metal_ratios: &STEEL,
    metal_t60: 2.0,
    braam: 0.0,
    braam_hz: 58.0,
    braam_t60: 2.0,
    sweep: 0.0,
    sweep_mode: Sweep::Arc,
    grain: 0.0,
    grain_hz: 900.0,
    grain_dur: 1.5,
    grain_rate: 220.0,
    rumble: 0.0,
    rumble_t60: 4.0,
    drive: 0.3,
    out: 1.0,
};

// ---------------------------------------------------------------------------
// Kinds
// ---------------------------------------------------------------------------

/// The cinematic impacts this voice can become.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ImpactKind {
    TrailerBoom,
    SubDrop,
    Braam,
    MetalHit,
    GlassShatterHit,
    CinematicStab,
    WhooshImpact,
    ReverseImpact,
    DistortedSlam,
    TaikoHit,
    AnvilStrike,
    GranularCollapse,
    RiserImpact,
    ThunderCrack,
    ConcreteSlam,
    BellImpact,
    DoomsdayHit,
    ImpactStack,
}

impl Default for ImpactKind {
    fn default() -> Self {
        ImpactKind::TrailerBoom
    }
}

impl ImpactKind {
    /// Every variant, in menu order.
    pub const ALL: &'static [ImpactKind] = &[
        ImpactKind::TrailerBoom,
        ImpactKind::SubDrop,
        ImpactKind::Braam,
        ImpactKind::MetalHit,
        ImpactKind::GlassShatterHit,
        ImpactKind::CinematicStab,
        ImpactKind::WhooshImpact,
        ImpactKind::ReverseImpact,
        ImpactKind::DistortedSlam,
        ImpactKind::TaikoHit,
        ImpactKind::AnvilStrike,
        ImpactKind::GranularCollapse,
        ImpactKind::RiserImpact,
        ImpactKind::ThunderCrack,
        ImpactKind::ConcreteSlam,
        ImpactKind::BellImpact,
        ImpactKind::DoomsdayHit,
        ImpactKind::ImpactStack,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            ImpactKind::TrailerBoom => "Trailer Boom",
            ImpactKind::SubDrop => "Sub Drop",
            ImpactKind::Braam => "Braam",
            ImpactKind::MetalHit => "Metal Hit",
            ImpactKind::GlassShatterHit => "Glass Shatter Hit",
            ImpactKind::CinematicStab => "Cinematic Stab",
            ImpactKind::WhooshImpact => "Whoosh Impact",
            ImpactKind::ReverseImpact => "Reverse Impact",
            ImpactKind::DistortedSlam => "Distorted Slam",
            ImpactKind::TaikoHit => "Taiko Hit",
            ImpactKind::AnvilStrike => "Anvil Strike",
            ImpactKind::GranularCollapse => "Granular Collapse",
            ImpactKind::RiserImpact => "Riser Impact",
            ImpactKind::ThunderCrack => "Thunder Crack",
            ImpactKind::ConcreteSlam => "Concrete Slam",
            ImpactKind::BellImpact => "Bell Impact",
            ImpactKind::DoomsdayHit => "Doomsday Hit",
            ImpactKind::ImpactStack => "Impact Stack",
        }
    }

    /// One-sentence blurb for the preset browser. Each names the layers used.
    pub fn description(&self) -> &'static str {
        match self {
            ImpactKind::TrailerBoom => {
                "The classic trailer hit: swept sub, short punch body, soft crack and a long dark tail."
            }
            ImpactKind::SubDrop => {
                "Almost pure sub - a 100 Hz to 28 Hz dive with a three-second decay and barely any transient."
            }
            ImpactKind::Braam => {
                "A cluster of nine detuned brass voices screaming in unison, saturated, over sub and tail."
            }
            ImpactKind::MetalHit => {
                "Bright crack into a long ringing steel-plate bank, with sub, body and a bright tail."
            }
            ImpactKind::GlassShatterHit => {
                "Sharp transient followed by a dense cloud of shattering glass grains over a short sub."
            }
            ImpactKind::CinematicStab => {
                "Tight, dry orchestral stab: short brass cluster, wood body, hard transient, small tail."
            }
            ImpactKind::WhooshImpact => {
                "Bandpassed noise sweeping up and back down for 850 ms, resolving into a full boom."
            }
            ImpactKind::ReverseImpact => {
                "An exponentially rising, spectrally opening swell that terminates exactly on the hit."
            }
            ImpactKind::DistortedSlam => {
                "Heavily overdriven body and sub with a metal edge - nonlinear and aggressive."
            }
            ImpactKind::TaikoHit => {
                "A huge membrane on Bessel ratios with a deep pitch drop, wooden shell and long tail."
            }
            ImpactKind::AnvilStrike => {
                "Blinding transient into a long inharmonic anvil ring over a tight concrete body."
            }
            ImpactKind::GranularCollapse => {
                "A structure coming apart: three seconds of thinning debris grains over a rumbling sub."
            }
            ImpactKind::RiserImpact => {
                "A 1.4 second tonal and noise riser climbing into a full-weight impact."
            }
            ImpactKind::ThunderCrack => {
                "A bright crack followed by five seconds of stochastic, irregular low rumble."
            }
            ImpactKind::ConcreteSlam => {
                "Dense, dead masonry body with heavy drive and a fast pitch drop - weight without ring."
            }
            ImpactKind::BellImpact => {
                "A struck bell on hum/prime/tierce ratios ringing for five seconds over an impact sub."
            }
            ImpactKind::DoomsdayHit => {
                "Every layer, maximum weight: a 26 Hz sub, membrane body, brass, steel, debris and rumble."
            }
            ImpactKind::ImpactStack => {
                "The everything-at-once option: whoosh run-up into the full five-layer stack with an 8 second tail."
            }
        }
    }

    fn recipe(self) -> Recipe {
        match self {
            // Swept sub + short punch + soft crack + long dark tail.
            ImpactKind::TrailerBoom => Recipe {
                life: 6.0,
                sub: 1.0,
                sub_hi: 78.0,
                sub_lo: 36.0,
                sub_tau: 0.16,
                sub_t60: 2.6,
                body: 0.55,
                body_hz: 95.0,
                body_ratios: &THUD,
                body_t60: 0.35,
                body_drop: 0.25,
                trans: 0.35,
                trans_hz: 900.0,
                trans_t60: 0.05,
                tail: 0.8,
                tail_t60: 3.2,
                tail_damp: 1400.0,
                drive: 0.25,
                out: 1.491,
                ..BASE
            },
            // Sub layer only, essentially. The reference chest-punch drop.
            ImpactKind::SubDrop => Recipe {
                life: 5.5,
                sub: 1.15,
                sub_hi: 100.0,
                sub_lo: 28.0,
                sub_tau: 0.26,
                sub_t60: 3.4,
                body: 0.2,
                body_hz: 70.0,
                body_t60: 0.18,
                body_drop: 0.1,
                trans: 0.15,
                trans_hz: 1400.0,
                trans_t60: 0.02,
                tail: 0.35,
                tail_t60: 2.0,
                tail_damp: 900.0,
                drive: 0.3,
                out: 1.631,
                ..BASE
            },
            // Brass cluster is the whole point; sub and tail support it.
            ImpactKind::Braam => Recipe {
                life: 5.0,
                sub: 0.7,
                sub_hi: 62.0,
                sub_lo: 40.0,
                sub_tau: 0.3,
                sub_t60: 2.2,
                body: 0.15,
                body_hz: 88.0,
                body_t60: 0.3,
                trans: 0.2,
                trans_hz: 1800.0,
                trans_t60: 0.03,
                tail: 0.7,
                tail_t60: 2.8,
                tail_damp: 2200.0,
                braam: 1.0,
                braam_hz: 58.0,
                braam_t60: 2.4,
                drive: 0.55,
                out: 1.030,
                ..BASE
            },
            // Steel plate: long inharmonic ring under a bright crack.
            ImpactKind::MetalHit => Recipe {
                life: 4.6,
                sub: 0.5,
                sub_hi: 70.0,
                sub_lo: 42.0,
                sub_tau: 0.12,
                sub_t60: 1.2,
                body: 0.35,
                body_hz: 160.0,
                body_ratios: &CONCRETE,
                body_t60: 0.25,
                trans: 0.7,
                trans_hz: 3000.0,
                trans_t60: 0.04,
                tail: 0.55,
                tail_t60: 2.4,
                tail_damp: 3500.0,
                metal: 0.85,
                metal_hz: 340.0,
                metal_ratios: &STEEL,
                metal_t60: 2.6,
                drive: 0.35,
                out: 1.591,
                ..BASE
            },
            // Debris cloud plus stretched glass modes.
            ImpactKind::GlassShatterHit => Recipe {
                life: 4.2,
                sub: 0.45,
                sub_hi: 72.0,
                sub_lo: 40.0,
                sub_tau: 0.1,
                sub_t60: 1.0,
                body: 0.25,
                body_hz: 200.0,
                body_ratios: &CONCRETE,
                body_t60: 0.15,
                trans: 0.85,
                trans_hz: 4500.0,
                trans_t60: 0.03,
                tail: 0.5,
                tail_t60: 2.0,
                tail_damp: 5000.0,
                metal: 0.35,
                metal_hz: 1400.0,
                metal_ratios: &GLASS,
                metal_t60: 0.9,
                grain: 0.9,
                grain_hz: 1600.0,
                grain_dur: 1.6,
                grain_rate: 280.0,
                drive: 0.2,
                out: 1.940,
                ..BASE
            },
            // Short braam + wood body: an orchestra hit, not a boom.
            ImpactKind::CinematicStab => Recipe {
                life: 2.8,
                sub: 0.8,
                sub_hi: 80.0,
                sub_lo: 44.0,
                sub_tau: 0.1,
                sub_t60: 1.1,
                body: 0.5,
                body_hz: 130.0,
                body_ratios: &WOOD,
                body_t60: 0.3,
                trans: 0.6,
                trans_hz: 2200.0,
                trans_t60: 0.035,
                tail: 0.5,
                tail_t60: 1.3,
                tail_damp: 2600.0,
                braam: 0.75,
                braam_hz: 87.0,
                braam_t60: 0.9,
                drive: 0.5,
                out: 1.298,
                ..BASE
            },
            // 850 ms noise arc into a full boom.
            ImpactKind::WhooshImpact => Recipe {
                pre: 0.85,
                life: 4.4,
                sub: 0.9,
                sub_hi: 76.0,
                sub_lo: 36.0,
                sub_tau: 0.18,
                sub_t60: 2.2,
                body: 0.45,
                body_hz: 110.0,
                body_t60: 0.3,
                trans: 0.6,
                trans_hz: 1800.0,
                trans_t60: 0.05,
                tail: 0.75,
                tail_t60: 2.6,
                tail_damp: 1800.0,
                sweep: 1.0,
                sweep_mode: Sweep::Arc,
                drive: 0.3,
                out: 1.491,
                ..BASE
            },
            // Rising exponential swell terminating on the transient.
            ImpactKind::ReverseImpact => Recipe {
                pre: 1.1,
                life: 4.4,
                sub: 0.95,
                sub_hi: 80.0,
                sub_lo: 34.0,
                sub_tau: 0.2,
                sub_t60: 2.4,
                body: 0.4,
                body_hz: 105.0,
                body_t60: 0.28,
                trans: 0.7,
                trans_hz: 2400.0,
                trans_t60: 0.045,
                tail: 0.8,
                tail_t60: 2.8,
                tail_damp: 1700.0,
                sweep: 0.95,
                sweep_mode: Sweep::Swell,
                drive: 0.3,
                out: 1.411,
                ..BASE
            },
            // Nonlinearity is the instrument here.
            ImpactKind::DistortedSlam => Recipe {
                life: 3.2,
                sub: 0.95,
                sub_hi: 88.0,
                sub_lo: 38.0,
                sub_tau: 0.12,
                sub_t60: 1.6,
                body: 0.8,
                body_hz: 120.0,
                body_ratios: &CONCRETE,
                body_t60: 0.3,
                body_drop: 0.35,
                trans: 0.75,
                trans_hz: 2000.0,
                trans_t60: 0.04,
                tail: 0.45,
                tail_t60: 1.6,
                tail_damp: 2000.0,
                metal: 0.25,
                metal_hz: 420.0,
                metal_t60: 0.7,
                drive: 0.95,
                out: 0.694,
                ..BASE
            },
            // Bessel membrane, large pitch drop, deep wooden shell.
            ImpactKind::TaikoHit => Recipe {
                life: 5.0,
                sub: 0.85,
                sub_hi: 66.0,
                sub_lo: 34.0,
                sub_tau: 0.22,
                sub_t60: 2.0,
                body: 1.0,
                body_hz: 78.0,
                body_ratios: &MEMBRANE,
                body_t60: 1.1,
                body_drop: 0.5,
                trans: 0.5,
                trans_hz: 1200.0,
                trans_t60: 0.045,
                tail: 0.6,
                tail_t60: 2.2,
                tail_damp: 1200.0,
                drive: 0.3,
                out: 1.528,
                ..BASE
            },
            // Almost no sub: this is a bright, ringing steel event.
            ImpactKind::AnvilStrike => Recipe {
                life: 5.5,
                sub: 0.35,
                sub_hi: 74.0,
                sub_lo: 44.0,
                sub_tau: 0.08,
                sub_t60: 0.8,
                body: 0.4,
                body_hz: 240.0,
                body_ratios: &CONCRETE,
                body_t60: 0.12,
                trans: 0.9,
                trans_hz: 5000.0,
                trans_t60: 0.02,
                tail: 0.5,
                tail_t60: 2.6,
                tail_damp: 4200.0,
                metal: 1.0,
                metal_hz: 520.0,
                metal_ratios: &ANVIL,
                metal_t60: 3.4,
                drive: 0.3,
                out: 1.721,
                ..BASE
            },
            // Three seconds of thinning debris over a rumbling sub.
            ImpactKind::GranularCollapse => Recipe {
                life: 5.0,
                sub: 0.6,
                sub_hi: 68.0,
                sub_lo: 32.0,
                sub_tau: 0.3,
                sub_t60: 2.4,
                body: 0.3,
                body_hz: 150.0,
                body_ratios: &CONCRETE,
                body_t60: 0.2,
                trans: 0.55,
                trans_hz: 2600.0,
                trans_t60: 0.04,
                tail: 0.7,
                tail_t60: 2.8,
                tail_damp: 2400.0,
                metal: 0.3,
                metal_hz: 600.0,
                metal_t60: 1.2,
                grain: 1.0,
                grain_hz: 700.0,
                grain_dur: 3.0,
                grain_rate: 320.0,
                drive: 0.35,
                out: 1.400,
                ..BASE
            },
            // Monotonic climb with a tonal component, then the hit.
            ImpactKind::RiserImpact => Recipe {
                pre: 1.4,
                life: 4.6,
                sub: 0.95,
                sub_hi: 82.0,
                sub_lo: 34.0,
                sub_tau: 0.2,
                sub_t60: 2.6,
                body: 0.45,
                body_hz: 115.0,
                body_t60: 0.3,
                trans: 0.7,
                trans_hz: 2600.0,
                trans_t60: 0.045,
                tail: 0.8,
                tail_t60: 3.0,
                tail_damp: 1900.0,
                metal: 0.2,
                metal_hz: 480.0,
                metal_t60: 1.4,
                sweep: 1.0,
                sweep_mode: Sweep::Up,
                drive: 0.35,
                out: 1.307,
                ..BASE
            },
            // Crack then stochastic rumble; the rumble is the character.
            ImpactKind::ThunderCrack => Recipe {
                life: 6.5,
                sub: 0.7,
                sub_hi: 72.0,
                sub_lo: 30.0,
                sub_tau: 0.25,
                sub_t60: 2.0,
                body: 0.3,
                body_hz: 120.0,
                body_ratios: &CONCRETE,
                body_t60: 0.2,
                trans: 1.0,
                trans_hz: 3500.0,
                trans_t60: 0.05,
                tail: 0.65,
                tail_t60: 3.4,
                tail_damp: 900.0,
                rumble: 1.0,
                rumble_t60: 5.0,
                drive: 0.35,
                out: 1.483,
                ..BASE
            },
            // Dead, dense body with heavy drive: weight without ring.
            ImpactKind::ConcreteSlam => Recipe {
                life: 3.2,
                sub: 0.85,
                sub_hi: 84.0,
                sub_lo: 38.0,
                sub_tau: 0.13,
                sub_t60: 1.5,
                body: 1.0,
                body_hz: 105.0,
                body_ratios: &CONCRETE,
                body_t60: 0.35,
                body_drop: 0.3,
                trans: 0.8,
                trans_hz: 2400.0,
                trans_t60: 0.035,
                tail: 0.5,
                tail_t60: 1.8,
                tail_damp: 1600.0,
                drive: 0.7,
                out: 0.944,
                ..BASE
            },
            // Long bell ring on hum/prime/tierce over an impact sub.
            ImpactKind::BellImpact => Recipe {
                life: 7.0,
                sub: 0.6,
                sub_hi: 70.0,
                sub_lo: 40.0,
                sub_tau: 0.15,
                sub_t60: 1.6,
                body: 0.25,
                body_hz: 180.0,
                body_ratios: &WOOD,
                body_t60: 0.2,
                trans: 0.55,
                trans_hz: 3200.0,
                trans_t60: 0.03,
                tail: 0.6,
                tail_t60: 3.0,
                tail_damp: 3000.0,
                metal: 0.9,
                metal_hz: 220.0,
                metal_ratios: &BELL,
                metal_t60: 5.5,
                drive: 0.2,
                out: 1.818,
                ..BASE
            },
            // Every layer, deepest sub, longest tail, heavy drive.
            ImpactKind::DoomsdayHit => Recipe {
                life: 7.8,
                sub: 1.2,
                sub_hi: 90.0,
                sub_lo: 26.0,
                sub_tau: 0.35,
                sub_t60: 4.0,
                body: 0.8,
                body_hz: 85.0,
                body_ratios: &MEMBRANE,
                body_t60: 0.8,
                body_drop: 0.45,
                trans: 0.8,
                trans_hz: 2200.0,
                trans_t60: 0.05,
                tail: 1.0,
                tail_t60: 4.5,
                tail_damp: 1300.0,
                metal: 0.5,
                metal_hz: 300.0,
                metal_t60: 3.0,
                braam: 0.8,
                braam_hz: 52.0,
                braam_t60: 3.0,
                grain: 0.4,
                grain_hz: 900.0,
                grain_dur: 2.0,
                grain_rate: 150.0,
                rumble: 0.5,
                rumble_t60: 4.0,
                drive: 0.8,
                out: 0.528,
                ..BASE
            },
            // Whoosh run-up into the full stack.
            ImpactKind::ImpactStack => Recipe {
                pre: 0.6,
                life: 7.0,
                sub: 1.1,
                sub_hi: 85.0,
                sub_lo: 30.0,
                sub_tau: 0.3,
                sub_t60: 3.4,
                body: 0.85,
                body_hz: 100.0,
                body_ratios: &MEMBRANE,
                body_t60: 0.6,
                body_drop: 0.35,
                trans: 0.9,
                trans_hz: 2600.0,
                trans_t60: 0.05,
                tail: 0.95,
                tail_t60: 4.0,
                tail_damp: 1800.0,
                metal: 0.6,
                metal_hz: 380.0,
                metal_t60: 2.4,
                braam: 0.7,
                braam_hz: 62.0,
                braam_t60: 2.4,
                sweep: 0.7,
                sweep_mode: Sweep::Arc,
                grain: 0.55,
                grain_hz: 1100.0,
                grain_dur: 2.0,
                grain_rate: 200.0,
                rumble: 0.35,
                rumble_t60: 3.5,
                drive: 0.6,
                out: 0.762,
                ..BASE
            },
        }
    }
}

// ---------------------------------------------------------------------------
// Params
// ---------------------------------------------------------------------------

/// Controls shared by every Kind.
///
/// The five level controls map onto the five named layers. Where a Kind has a
/// character layer, it rides on the level control it belongs to musically:
/// the brass cluster follows `body_level`, the granular debris follows
/// `metal_level`, the whoosh/riser/reverse run-up follows `transient_level`,
/// and the thunder rumble follows `tail_level`.
///
/// `sub_level`, `body_level`, `transient_level`, `tail_level`, `metal_level`,
/// `drive` and `level` are read live on every sample. `sub_sweep`, `sub_time`,
/// `length`, `brightness` and `humanize` are latched at `note_on`, since they
/// set filter coefficients and envelope rates.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ImpactParams {
    pub kind: ImpactKind,

    /// Level of the swept sub layer — the weight you feel.
    pub sub_level: f32,
    /// Level of the body/punch layer, and of the brass cluster where present.
    pub body_level: f32,
    /// Level of the attack transient, and of the whoosh/riser/reverse run-up.
    pub transient_level: f32,
    /// Level of the reverberant tail, and of the thunder rumble.
    pub tail_level: f32,
    /// Level of the inharmonic metal bank, and of the granular debris cloud.
    pub metal_level: f32,

    /// Depth of the sub's downward pitch sweep. 0 = no sweep, 1 = as designed,
    /// 2 = twice the interval (floored at 12 Hz).
    pub sub_sweep: f32,
    /// Time scaling of the sub sweep. Larger is a slower, longer dive.
    pub sub_time: f32,

    /// Global decay/length multiplier applied to every envelope and the tail.
    pub length: f32,
    /// Saturation amount, 0..1. 0.5 is the Kind's designed drive; 1.0 doubles it.
    pub drive: f32,
    /// Spectral tilt, 0..1. 0.5 is neutral; scales every filter corner by a
    /// factor of 0.43 to 2.3.
    pub brightness: f32,
    /// Per-hit variation in strike position, detune, level and timing. Without
    /// this, repeated hits machine-gun and the illusion collapses instantly.
    pub humanize: f32,
    /// Output level.
    pub level: f32,
}

impl Default for ImpactParams {
    fn default() -> Self {
        ImpactParams {
            kind: ImpactKind::TrailerBoom,
            sub_level: 1.0,
            body_level: 1.0,
            transient_level: 1.0,
            tail_level: 1.0,
            metal_level: 1.0,
            sub_sweep: 1.0,
            sub_time: 1.0,
            length: 1.0,
            drive: 0.5,
            brightness: 0.5,
            humanize: 0.7,
            level: 1.0,
        }
    }
}

// ---------------------------------------------------------------------------
// Voice
// ---------------------------------------------------------------------------

/// One short inharmonic grain of debris: a resonator struck once, with a
/// sample countdown so the slot can be recycled.
#[derive(Clone, Copy, Default)]
struct Grain {
    m: Mode,
    life: u32,
}

/// A single cinematic impact. One voice serves every Kind by switching its
/// layer configuration on `note_on`.
pub struct ImpactVoice {
    sr: f32,
    inv_sr: f32,
    rec: Recipe,
    rng: Rng,
    active: bool,
    n: u32,
    /// Sample index at which the impact layers fire (after any run-up).
    hit_n: u32,
    life_n: u32,
    fade_n: u32,
    min_n: u32,
    gain: f32,
    bright: f32,
    /// Level compensation for white noise fed into a filter whose bandwidth is
    /// fixed in Hz (lowpass, bandpass). `sqrt(sr / SR_REF)`.
    nz_g: f32,

    // Drive stage, refreshed at control rate.
    dr_g: f32,
    dr_mk: f32,

    // --- SUB ---
    sub_ph: f32,
    sub_f: f32,
    sub_target: f32,
    sub_glide_k: f32,
    sub_env: f32,
    sub_dec: f32,
    sub_atk: f32,
    sub_atk_k: f32,
    sub_amp: f32,

    // --- BODY ---
    body: [Mode; MAX_BODY],
    body_f: [f32; MAX_BODY],
    body_t: [f32; MAX_BODY],
    n_body: usize,
    body_amp: f32,
    body_pitch: f32,
    body_pitch_k: f32,
    body_retune: bool,

    // --- METAL ---
    metal: [Mode; MAX_METAL],
    n_metal: usize,
    metal_amp: f32,

    // --- TRANSIENT ---
    tr_hp: Biquad,
    tr_lp: OnePole,
    tr_env: f32,
    tr_k: f32,
    tr_air: f32,
    tr_air_k: f32,
    tr_amp: f32,
    /// Complementary compensation for the crack: a highpass keeps everything
    /// from its corner up to Nyquist, so its noise bandwidth *grows* with the
    /// sample rate. This pulls it back to the `SR_REF` level.
    tr_hp_g: f32,

    // --- BRAAM ---
    br_ph: [f32; BRAAM_N],
    br_f: [f32; BRAAM_N],
    br_w: [f32; BRAAM_N],
    br_lp: Biquad,
    br_fc0: f32,
    br_fc1: f32,
    br_open: f32,
    br_open_k: f32,
    br_atk: f32,
    br_atk_k: f32,
    br_dec: f32,
    br_dec_k: f32,
    br_pitch: f32,
    br_pitch_k: f32,
    br_amp: f32,

    // --- SWEEP (whoosh / riser / reverse) ---
    sw_bp: Biquad,
    sw_ph: f32,
    sw_inc: f32,
    sw_tone: f32,
    sw_cur: f32,
    sw_post: f32,
    sw_post_k: f32,
    sw_amp: f32,

    // --- GRAINS ---
    grains: [Grain; MAX_GRAINS],
    grain_next: u32,
    grain_end: u32,
    grain_amp: f32,
    grain_hz: f32,
    grain_len: f32,

    // --- RUMBLE ---
    rmb_lp1: OnePole,
    rmb_lp2: OnePole,
    rmb_bp: Biquad,
    rmb_env: f32,
    rmb_k: f32,
    rmb_g: f32,
    rmb_tgt: f32,
    rmb_step: u32,
    rmb_smooth: f32,
    /// Per-sample rise of the rumble fade-in, derived from the sample rate so
    /// the thunder emerges over the same 55 ms at every rate.
    rmb_rise: f32,
    rmb_amp: f32,

    // --- TAIL (FDN) ---
    fdn: [DelayLine; FDN_N],
    fdn_d: [f32; FDN_N],
    fdn_g: [f32; FDN_N],
    fdn_damp: [OnePole; FDN_N],
    tail_hp: Biquad,
    tail_amp: f32,
    tail_send: f32,

    // --- housekeeping ---
    follow: f32,
    rel_k: f32,
    /// Counts defensive non-finite catches. Should always be zero; the tests
    /// assert it, which turns the safety net into a bug detector.
    nonfinite: u32,
}

impl ImpactVoice {
    pub fn new(sample_rate: f32) -> Self {
        let sr = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let mut v = ImpactVoice {
            sr,
            inv_sr: 1.0 / sr,
            rec: BASE,
            rng: Rng::new(0x1_9AC7),
            active: false,
            n: 0,
            hit_n: 0,
            life_n: 0,
            fade_n: 1,
            min_n: 0,
            gain: 0.0,
            bright: 1.0,
            nz_g: 1.0,
            dr_g: 1.0,
            dr_mk: 1.0,
            sub_ph: 0.0,
            sub_f: 60.0,
            sub_target: 40.0,
            sub_glide_k: 0.0,
            sub_env: 0.0,
            sub_dec: 0.0,
            sub_atk: 0.0,
            sub_atk_k: 0.0,
            sub_amp: 0.0,
            body: [Mode::default(); MAX_BODY],
            body_f: [0.0; MAX_BODY],
            body_t: [0.0; MAX_BODY],
            n_body: 0,
            body_amp: 0.0,
            body_pitch: 1.0,
            body_pitch_k: 0.0,
            body_retune: false,
            metal: [Mode::default(); MAX_METAL],
            n_metal: 0,
            metal_amp: 0.0,
            tr_hp: Biquad::default(),
            tr_lp: OnePole::default(),
            tr_env: 0.0,
            tr_k: 0.0,
            tr_air: 0.0,
            tr_air_k: 0.0,
            tr_amp: 0.0,
            tr_hp_g: 1.0,
            br_ph: [0.0; BRAAM_N],
            br_f: [0.0; BRAAM_N],
            br_w: [0.0; BRAAM_N],
            br_lp: Biquad::default(),
            br_fc0: 200.0,
            br_fc1: 3000.0,
            br_open: 0.0,
            br_open_k: 0.0,
            br_atk: 0.0,
            br_atk_k: 0.0,
            br_dec: 1.0,
            br_dec_k: 0.0,
            br_pitch: 1.0,
            br_pitch_k: 0.0,
            br_amp: 0.0,
            sw_bp: Biquad::default(),
            sw_ph: 0.0,
            sw_inc: 0.0,
            sw_tone: 0.0,
            sw_cur: 0.0,
            sw_post: 1.0,
            sw_post_k: 0.0,
            sw_amp: 0.0,
            grains: [Grain::default(); MAX_GRAINS],
            grain_next: u32::MAX,
            grain_end: 0,
            grain_amp: 0.0,
            grain_hz: 900.0,
            grain_len: 1.0,
            rmb_lp1: OnePole::default(),
            rmb_lp2: OnePole::default(),
            rmb_bp: Biquad::default(),
            rmb_env: 0.0,
            rmb_k: 0.0,
            rmb_g: 0.5,
            rmb_tgt: 0.5,
            rmb_step: 1,
            rmb_smooth: 0.0,
            rmb_rise: 0.0004,
            rmb_amp: 0.0,
            fdn: Self::alloc_fdn(sr),
            fdn_d: [0.0; FDN_N],
            fdn_g: [0.0; FDN_N],
            fdn_damp: [OnePole::default(); FDN_N],
            tail_hp: Biquad::default(),
            tail_amp: 0.0,
            tail_send: 0.0,
            follow: 0.0,
            rel_k: 0.0,
            nonfinite: 0,
        };
        v.configure_rate();
        v
    }

    fn alloc_fdn(sr: f32) -> [DelayLine; FDN_N] {
        let n = |ms: f32| ((ms * 0.001 * sr) as usize).max(8) + 8;
        [
            DelayLine::new(n(FDN_MS[0])),
            DelayLine::new(n(FDN_MS[1])),
            DelayLine::new(n(FDN_MS[2])),
            DelayLine::new(n(FDN_MS[3])),
        ]
    }

    /// Recompute everything that depends only on the sample rate.
    fn configure_rate(&mut self) {
        for i in 0..FDN_N {
            self.fdn_d[i] = (FDN_MS[i] * 0.001 * self.sr).max(4.0);
        }
        self.rel_k = tau_k(0.1, self.sr, 1.0);
        self.rmb_step = (0.035 * self.sr).max(4.0) as u32;
        self.rmb_rise = 1.0 / (0.055 * self.sr).max(1.0);
        self.nz_g = (self.sr / SR_REF).sqrt();
    }

    /// Reallocates the tail delay lines, so it must not be called from the
    /// audio thread.
    pub fn set_sample_rate(&mut self, sr: f32) {
        let s = if sr.is_finite() {
            sr.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        if (s - self.sr).abs() < 0.5 {
            return;
        }
        self.sr = s;
        self.inv_sr = 1.0 / s;
        self.fdn = Self::alloc_fdn(s);
        self.configure_rate();
        self.reset();
    }

    /// Clears every filter, resonator and delay line and frees the voice.
    pub fn reset(&mut self) {
        self.active = false;
        self.n = 0;
        self.gain = 0.0;
        self.follow = 0.0;
        self.sub_env = 0.0;
        self.sub_amp = 0.0;
        self.tr_env = 0.0;
        self.tr_air = 0.0;
        self.br_amp = 0.0;
        self.grain_amp = 0.0;
        self.rmb_amp = 0.0;
        self.tail_amp = 0.0;
        self.metal_amp = 0.0;
        self.body_amp = 0.0;
        self.sw_amp = 0.0;
        self.n_body = 0;
        self.n_metal = 0;
        for m in &mut self.body {
            m.reset();
        }
        for m in &mut self.metal {
            m.reset();
        }
        for g in &mut self.grains {
            g.m.reset();
            g.life = 0;
        }
        for d in &mut self.fdn {
            d.clear();
        }
        for f in &mut self.fdn_damp {
            f.reset();
        }
        self.tr_hp.reset();
        self.tr_lp.reset();
        self.br_lp.reset();
        self.sw_bp.reset();
        self.rmb_lp1.reset();
        self.rmb_lp2.reset();
        self.rmb_bp.reset();
        self.tail_hp.reset();
    }

    /// True until the voice has finished ringing. Guaranteed to become false
    /// within 8 seconds of `note_on`, and sooner once the output is inaudible.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Impacts are one-shots. Releasing the key must **not** truncate an 8
    /// second boom, so this deliberately does nothing; the voice frees itself
    /// when its tail has decayed.
    pub fn note_off(&mut self) {}

    /// Fires a new impact, fully re-initialising every layer. A stolen voice
    /// carries nothing over.
    pub fn note_on(&mut self, freq_hz: f32, velocity: f32, p: &ImpactParams, rng: &mut Rng) {
        // Fresh deterministic stream per hit, seeded from the caller's, so two
        // identical calls in a row still differ.
        self.rng = Rng::new(rng.next_u64());
        self.reset();

        let rec = p.kind.recipe();
        self.rec = rec;
        let sr = self.sr;
        let nyq = sr * 0.45;

        let vel = san(velocity, 0.0, 1.0, 1.0).max(0.02);
        let hum = san(p.humanize, 0.0, 1.0, 0.7);
        let len = san(p.length, 0.1, 3.0, 1.0);
        let bright = (2.0f32).powf((san(p.brightness, 0.0, 1.0, 0.5) - 0.5) * 2.4);
        self.bright = bright;

        // Key tracking. Impacts are one-shots but must still be playable: the
        // body/metal/braam/grain layers track fully, the sub only at the square
        // root so it stays in the chest register across the keyboard.
        let f = san(freq_hz, 8.0, 12_000.0, REF_HZ);
        let kr = (f / REF_HZ).clamp(0.25, 4.0);
        let kr_sub = kr.sqrt();

        // Per-hit level and timing jitter. Real impacts never repeat exactly.
        let lvl_jit = 1.0 + hum * self.rng.range(-0.09, 0.05);
        self.gain = rec.out * (0.35 + 0.65 * vel.powf(0.7)) * lvl_jit;

        let total = (rec.pre + rec.life * len).clamp(0.05, MAX_LIFE);
        self.life_n = ((total * sr) as u32).max(2);
        self.fade_n = ((0.06 * sr) as u32).max(2);
        // `total` is capped at MAX_LIFE but `pre` is not, so clamp the hit into
        // the voice's life: a run-up longer than the cap would otherwise fade
        // the voice out before its impact ever fired.
        self.hit_n = ((rec.pre * sr) as u32).min(self.life_n - 1);
        self.min_n = self
            .hit_n
            .saturating_add((0.08 * sr) as u32)
            .min(self.life_n);
        self.n = 0;
        self.active = true;
        self.follow = 1.0;

        // ---- SUB -------------------------------------------------------
        // f(t) = lo + (hi - lo) * exp(-t/tau), realised as an exact one-pole
        // approach so the glide costs three flops a sample.
        if rec.sub > 0.0 {
            let depth = san(p.sub_sweep, 0.0, 2.0, 1.0);
            let time = san(p.sub_time, 0.1, 4.0, 1.0);
            let hi = rec.sub_hi * kr_sub * (1.0 + hum * self.rng.range(-0.07, 0.07));
            let lo = (hi - (rec.sub_hi - rec.sub_lo) * kr_sub * depth).clamp(12.0, hi);
            self.sub_f = hi;
            self.sub_target = lo;
            self.sub_glide_k = tau_k(rec.sub_tau * time, sr, 1.0);
            self.sub_dec = t60_k(rec.sub_t60 * len, sr);
            self.sub_atk = 0.0;
            self.sub_atk_k = tau_k(0.0025, sr, 1.0);
            self.sub_env = 1.0;
            self.sub_ph = 0.0;
            self.sub_amp = rec.sub * 0.62 * vel.powf(0.5);
        }

        // ---- BODY ------------------------------------------------------
        if rec.body > 0.0 {
            let base = rec.body_hz * kr * (1.0 + hum * self.rng.range(-0.04, 0.04));
            // Strike position: an off-centre hit puts more energy into the
            // higher modes, exactly as on a real head.
            let pos = hum * self.rng.next_f32();
            let drop = rec.body_drop;
            let mut w = [0.0f32; MAX_BODY];
            let mut sum = 0.0f32;
            self.n_body = 0;
            for (i, r) in rec.body_ratios.iter().enumerate() {
                if self.n_body >= MAX_BODY {
                    break;
                }
                let detune = 1.0 + hum * self.rng.range(-0.025, 0.025);
                let fr = base * r * detune;
                // Skip, never clamp: the peak frequency is the dropped one.
                if fr * (1.0 + drop) >= nyq || fr < 1.0 {
                    continue;
                }
                let k = self.n_body;
                self.body_f[k] = fr;
                self.body_t[k] = (rec.body_t60 * len / (1.0 + i as f32 * 0.45)).max(0.01);
                w[k] = (1.0 + pos * i as f32 * 0.3) / (1.0 + i as f32 * 0.85)
                    * (1.0 + hum * self.rng.range(-0.3, 0.3)).max(0.05);
                sum += w[k];
                self.n_body += 1;
            }
            let inv = if sum > 1.0e-6 { 1.0 / sum } else { 0.0 };
            self.body_pitch = 1.0 + drop;
            // Relax the pitch back over ~90 ms — the tension release of a
            // struck head, and the reason a tom is recognisable.
            self.body_pitch_k = tau_k(0.09, sr, CTL_DIV as f32);
            self.body_retune = drop > 0.001;
            for k in 0..self.n_body {
                let fr = self.body_f[k] * self.body_pitch;
                self.body[k].set(fr, self.body_t[k], sr);
                // An impulse of A*sin(w) into a two-pole resonator yields a
                // sinusoid of peak A, so this keeps low modes from exploding.
                let wv = 2.0 * PI * fr / sr;
                self.body[k].strike(w[k] * inv * wv.sin());
            }
            self.body_amp = rec.body * 0.55 * vel.powf(0.6);
        }

        // ---- METAL -----------------------------------------------------
        if rec.metal > 0.0 {
            let base = rec.metal_hz * kr * (1.0 + hum * self.rng.range(-0.05, 0.05));
            let mut w = [0.0f32; MAX_METAL];
            let mut mf = [0.0f32; MAX_METAL];
            let mut sum = 0.0f32;
            self.n_metal = 0;
            for (i, r) in rec.metal_ratios.iter().enumerate() {
                if self.n_metal >= MAX_METAL {
                    break;
                }
                let fr = base * r * (1.0 + hum * self.rng.range(-0.02, 0.02));
                // Skip above Nyquist rather than clamping: a clamped partial is
                // a wrong partial, and a dense bank of them is a wall of noise.
                if fr >= nyq || fr < 1.0 {
                    continue;
                }
                let k = self.n_metal;
                // Radiation losses rise with frequency: high partials die first
                // or the ring turns into a metallic buzz.
                let t60 = (rec.metal_t60 * len / (1.0 + i as f32 * 0.35)).max(0.01);
                self.metal[k].set(fr, t60, sr);
                mf[k] = fr;
                w[k] =
                    (1.0 + hum * self.rng.range(-0.35, 0.35)).max(0.05) / (1.0 + i as f32 * 0.55);
                sum += w[k];
                self.n_metal += 1;
            }
            let inv = if sum > 1.0e-6 { 1.0 / sum } else { 0.0 };
            for k in 0..self.n_metal {
                let wv = 2.0 * PI * mf[k] / sr;
                self.metal[k].strike(w[k] * inv * wv.sin());
            }
            self.metal_amp = rec.metal * 0.5 * vel.powf(0.8);
        }

        // ---- TRANSIENT -------------------------------------------------
        if rec.trans > 0.0 {
            // Harder hits are shorter contacts, so velocity moves the corner,
            // not just the level.
            let hz = (rec.trans_hz * bright * (0.6 + 0.6 * vel)).clamp(60.0, nyq);
            self.tr_hp.highpass(hz, 0.7, sr);
            self.tr_lp.set_cutoff((320.0 * bright).clamp(40.0, nyq), sr);
            // The crack's noise bandwidth is everything from `hz` to Nyquist, so
            // it grows with the sample rate; normalise it back to `SR_REF`. The
            // clamp keeps the correction sane at absurd rates, where the
            // passband can collapse to almost nothing.
            let band = |s: f32| (1.0 - 2.0 * hz / s).max(0.02);
            self.tr_hp_g = (band(SR_REF) / band(sr)).sqrt().clamp(0.5, 2.0);
            self.tr_env = 1.0;
            self.tr_k = t60_k(rec.trans_t60 * (0.7 + 0.6 * (1.0 - vel)), sr);
            self.tr_air = 1.0;
            self.tr_air_k = t60_k(0.045 * len.min(1.5), sr);
            self.tr_amp =
                rec.trans * 0.5 * vel.powf(1.15) * (1.0 + hum * self.rng.range(-0.15, 0.15));
        }

        // ---- BRAAM -----------------------------------------------------
        if rec.braam > 0.0 {
            let base = rec.braam_hz * kr;
            let mut sum = 0.0f32;
            for i in 0..BRAAM_N {
                let (ratio, weight) = BRAAM_INTERVALS[i];
                // +/- 25 cents of section detune, jittered per hit. This spread
                // is what makes nine voices sound like a section rather than a
                // chorus effect.
                let cents = self.rng.range(-25.0, 25.0) * (0.35 + 0.65 * hum);
                let fr = base * ratio * (2.0f32).powf(cents / 1200.0);
                self.br_f[i] = fr.clamp(8.0, nyq);
                self.br_w[i] = weight;
                self.br_ph[i] = self.rng.next_f32();
                sum += weight;
            }
            let inv = if sum > 1.0e-6 { 1.0 / sum } else { 0.0 };
            for i in 0..BRAAM_N {
                self.br_w[i] *= inv;
            }
            self.br_fc0 = (220.0 * bright).clamp(40.0, nyq);
            self.br_fc1 = (3400.0 * bright).clamp(self.br_fc0, nyq);
            self.br_open = 0.0;
            // The filter opens over ~450 ms: the section leaning into the note.
            self.br_open_k = tau_k(0.45, sr, CTL_DIV as f32);
            self.br_atk = 0.0;
            self.br_atk_k = tau_k(0.045, sr, 1.0);
            self.br_dec = 1.0;
            self.br_dec_k = t60_k(rec.braam_t60 * len, sr);
            // Slight upward swell: brass players push sharp as they crescendo.
            self.br_pitch = 0.982;
            self.br_pitch_k = tau_k(0.3, sr, CTL_DIV as f32);
            self.br_lp.lowpass(self.br_fc0, 0.8, sr);
            self.br_amp = rec.braam * 0.72 * vel.powf(0.7);
        }

        // ---- SWEEP -----------------------------------------------------
        if rec.sweep > 0.0 && self.hit_n > 0 {
            self.sw_bp.bandpass(400.0, 1.1, sr);
            self.sw_ph = self.rng.next_f32();
            self.sw_inc = 0.0;
            self.sw_tone = 0.0;
            self.sw_cur = 0.0;
            self.sw_post = 1.0;
            self.sw_post_k = t60_k(0.09, sr);
            // Deliberately well under the impact's level: the run-up is a
            // gesture pointing at the hit, not a competitor for it.
            self.sw_amp = rec.sweep * 0.22 * (1.0 + hum * self.rng.range(-0.12, 0.12));
        }

        // ---- GRAINS ----------------------------------------------------
        if rec.grain > 0.0 {
            self.grain_hz = rec.grain_hz * kr;
            self.grain_len = len;
            self.grain_end = self.hit_n + ((rec.grain_dur * len * sr) as u32);
            self.grain_next = self.hit_n;
            self.grain_amp = rec.grain * 0.11 * vel.powf(0.8);
        } else {
            self.grain_next = u32::MAX;
        }

        // ---- RUMBLE ----------------------------------------------------
        if rec.rumble > 0.0 {
            self.rmb_lp1
                .set_cutoff((150.0 * bright).clamp(20.0, nyq), sr);
            self.rmb_lp2
                .set_cutoff((110.0 * bright).clamp(20.0, nyq), sr);
            self.rmb_bp
                .bandpass((58.0 * kr_sub).clamp(20.0, nyq), 1.4, sr);
            self.rmb_env = 0.0;
            self.rmb_k = t60_k(rec.rumble_t60 * len, sr);
            self.rmb_g = 0.4;
            self.rmb_tgt = 0.8;
            self.rmb_smooth = tau_k(0.05, sr, 1.0);
            self.rmb_amp = rec.rumble * 0.55 * vel.powf(0.7);
        }

        // ---- TAIL ------------------------------------------------------
        if rec.tail > 0.0 {
            let t60 = (rec.tail_t60 * len).clamp(0.05, MAX_LIFE);
            for i in 0..FDN_N {
                // Per-line feedback for the requested T60 at that line length.
                let g = (-6.9078 * self.fdn_d[i] / (t60 * sr)).exp();
                self.fdn_g[i] = g.clamp(0.0, 0.9995);
                self.fdn_damp[i].set_cutoff((rec.tail_damp * bright).clamp(60.0, nyq), sr);
            }
            self.tail_hp.highpass(42.0, 0.7, sr);
            self.tail_amp = rec.tail * 0.42;
            self.tail_send = 0.55;
        }

        self.control(p);
    }

    // -- control rate ----------------------------------------------------

    fn control(&mut self, p: &ImpactParams) {
        let d = san(p.drive, 0.0, 1.0, 0.5);
        let dr = (self.rec.drive * d * 2.0).clamp(0.0, 1.0);
        self.dr_g = 1.0 + dr * 9.0;
        // Blend from unity small-signal gain at zero drive to a peak-preserving
        // makeup once the curve is fully into its clipping region.
        self.dr_mk = (1.0 - dr) / self.dr_g + 1.5 * dr;

        // The control-rate envelopes describe what happens *after* the strike, so
        // they must not start running during a run-up. Without this gate a
        // Kind with a `pre` of 0.6-1.4 s has already burned off its body pitch
        // drop, its braam filter opening and its braam pitch swell by the time
        // the impact layers are unmuted — the modelling is there but inaudible.
        let struck = self.n >= self.hit_n;

        if self.br_amp > 0.0 && struck {
            // Once the filter is open there is nothing left to retune, and
            // recomputing biquad coefficients costs two transcendentals a tick.
            if self.br_open < 0.9995 {
                self.br_open += (1.0 - self.br_open) * self.br_open_k;
                let fc = self.br_fc0 + (self.br_fc1 - self.br_fc0) * self.br_open;
                self.br_lp
                    .lowpass(fc.clamp(30.0, self.sr * 0.45), 0.8, self.sr);
            }
            self.br_pitch += (1.0 - self.br_pitch) * self.br_pitch_k;
        }

        if self.sw_amp > 0.0 && self.hit_n > 0 {
            let u = (self.n as f32 / self.hit_n as f32).min(1.0);
            // Duck the last few percent of the run-up so the gesture peaks just
            // *before* the transient instead of masking it.
            let duck = 1.0 - 0.45 * u.powi(6);
            let (fc, a, tone) = match self.rec.sweep_mode {
                // Doppler-like arc: 260 Hz up to ~4 kHz and back down.
                Sweep::Arc => (
                    260.0 * (16.0f32).powf((PI * u).sin()),
                    u.powf(1.6) * duck,
                    0.0,
                ),
                // Monotonic climb with a rising tonal partner.
                Sweep::Up => (
                    180.0 * (30.0f32).powf(u.powf(1.4)),
                    u * u * duck,
                    150.0 * (12.0f32).powf(u.powf(1.5)),
                ),
                // Mirror of an exponential decay: the reverse signature.
                Sweep::Swell => (
                    200.0 * (22.0f32).powf(u.powf(1.2)),
                    ((4.0 * u).exp() - 1.0) * (1.0 / 53.598),
                    0.0,
                ),
            };
            self.sw_bp
                .bandpass((fc * self.bright).clamp(30.0, self.sr * 0.45), 1.1, self.sr);
            self.sw_inc = (tone * self.bright).clamp(0.0, self.sr * 0.4) * self.inv_sr;
            self.sw_tone = if tone > 0.0 { 0.5 } else { 0.0 };
            if self.n >= self.hit_n {
                // The gesture does not stop dead at the hit; it bleeds through.
                self.sw_post *= self.sw_post_k.powi(CTL_DIV as i32);
            }
            self.sw_cur = a.clamp(0.0, 1.0) * self.sw_amp * self.sw_post;
        }

        if self.body_retune && self.n_body > 0 && struck {
            self.body_pitch += (1.0 - self.body_pitch) * self.body_pitch_k;
            // Land exactly on the nominal pitch and stop: retuning eight modes
            // is eight `exp` and eight `cos` per tick, and once the head has
            // relaxed there is nothing left to hear from it.
            if (self.body_pitch - 1.0).abs() < 1.0e-4 {
                self.body_pitch = 1.0;
                self.body_retune = false;
            }
            for k in 0..self.n_body {
                self.body[k].set(self.body_f[k] * self.body_pitch, self.body_t[k], self.sr);
            }
        }
    }

    // -- layers ----------------------------------------------------------

    #[inline]
    fn sub_step(&mut self) -> f32 {
        if self.sub_amp <= 0.0 || self.n < self.hit_n {
            return 0.0;
        }
        self.sub_f += (self.sub_target - self.sub_f) * self.sub_glide_k;
        self.sub_ph += self.sub_f * self.inv_sr;
        if self.sub_ph >= 1.0 {
            self.sub_ph -= 1.0;
        }
        self.sub_atk += (1.0 - self.sub_atk) * self.sub_atk_k;
        self.sub_env *= self.sub_dec;
        (self.sub_ph * 2.0 * PI).sin() * self.sub_env * self.sub_atk * self.sub_amp
    }

    #[inline]
    fn body_step(&mut self) -> f32 {
        if self.body_amp <= 0.0 || self.n < self.hit_n {
            return 0.0;
        }
        let mut s = 0.0;
        for k in 0..self.n_body {
            s += self.body[k].process();
        }
        s * self.body_amp
    }

    #[inline]
    fn metal_step(&mut self) -> f32 {
        if self.metal_amp <= 0.0 || self.n < self.hit_n {
            return 0.0;
        }
        let mut s = 0.0;
        for k in 0..self.n_metal {
            s += self.metal[k].process();
        }
        s * self.metal_amp
    }

    #[inline]
    fn trans_step(&mut self) -> f32 {
        if self.tr_amp <= 0.0 || self.n < self.hit_n {
            return 0.0;
        }
        let noise = self.rng.bipolar();
        self.tr_env *= self.tr_k;
        self.tr_air *= self.tr_air_k;
        // Crack (highpassed) defines the instant; air (lowpassed) gives the
        // attack a size so it does not sound like a click on a speaker cone.
        let crack = self.tr_hp.process(noise) * self.tr_env * self.tr_hp_g;
        let air = self.tr_lp.process(noise) * self.tr_air * 0.55 * self.nz_g;
        (crack + air) * self.tr_amp
    }

    #[inline]
    fn braam_step(&mut self) -> f32 {
        if self.br_amp <= 0.0 || self.n < self.hit_n {
            return 0.0;
        }
        let mut s = 0.0;
        for i in 0..BRAAM_N {
            let inc = (self.br_f[i] * self.br_pitch * self.inv_sr).clamp(0.0, 0.45);
            let mut ph = self.br_ph[i] + inc;
            if ph >= 1.0 {
                ph -= 1.0;
            }
            self.br_ph[i] = ph;
            s += (2.0 * ph - 1.0 - poly_blep(ph, inc)) * self.br_w[i];
        }
        self.br_atk += (1.0 - self.br_atk) * self.br_atk_k;
        self.br_dec *= self.br_dec_k;
        self.br_lp.process(s) * self.br_atk * self.br_dec * self.br_amp
    }

    #[inline]
    fn sweep_step(&mut self) -> f32 {
        if self.sw_amp <= 0.0 {
            return 0.0;
        }
        // Narrowband: the bandpass keeps a fixed Hz bandwidth, so the noise has
        // to be scaled with the rate or the whole gesture loses 3 dB an octave.
        let noise = self.rng.bipolar() * self.nz_g;
        let mut s = self.sw_bp.process(noise) * 2.2;
        if self.sw_tone > 0.0 {
            self.sw_ph += self.sw_inc;
            if self.sw_ph >= 1.0 {
                self.sw_ph -= 1.0;
            }
            let inc = self.sw_inc;
            s += (2.0 * self.sw_ph - 1.0 - poly_blep(self.sw_ph, inc)) * self.sw_tone;
        }
        s * self.sw_cur
    }

    fn spawn_grain(&mut self) {
        let t = (self.n.saturating_sub(self.hit_n)) as f32 * self.inv_sr;
        // Debris thins out as it settles: a Poisson-ish rate with a 0.8 s
        // half-life, jittered so the cloud never sounds metered.
        let rate = (self.rec.grain_rate * (-t / 0.8).exp()).max(8.0);
        let iv = ((self.sr / rate) * self.rng.range(0.35, 1.75)).max(2.0) as u32;
        self.grain_next = self.n.saturating_add(iv.max(2));

        let f = self.grain_hz
            * DEBRIS[self.rng.below(DEBRIS.len())]
            * (1.0 + self.rng.range(-0.06, 0.06));
        if f >= self.sr * 0.45 || f < 20.0 {
            return;
        }
        let t60 = self.rng.range(0.02, 0.18) * self.grain_len.min(2.0);
        let amp = self.rng.range(0.25, 1.0) * (-t / 1.2).exp();

        // Reuse a free slot; if the cloud is saturated, steal the oldest.
        let mut idx = 0usize;
        let mut best = u32::MAX;
        for (i, g) in self.grains.iter().enumerate() {
            if g.life == 0 {
                idx = i;
                break;
            }
            if g.life < best {
                best = g.life;
                idx = i;
            }
        }
        let w = 2.0 * PI * f * self.inv_sr;
        self.grains[idx].m.set(f, t60, self.sr);
        self.grains[idx].m.strike(amp * w.sin());
        self.grains[idx].life = ((t60 * self.sr) as u32).max(2);
    }

    #[inline]
    fn grain_step(&mut self) -> f32 {
        if self.grain_amp <= 0.0 {
            return 0.0;
        }
        if self.n >= self.grain_next && self.n < self.grain_end {
            self.spawn_grain();
        }
        let mut s = 0.0;
        for g in &mut self.grains {
            if g.life > 0 {
                g.life -= 1;
                s += g.m.process();
            }
        }
        s * self.grain_amp
    }

    #[inline]
    fn rumble_step(&mut self) -> f32 {
        if self.rmb_amp <= 0.0 || self.n < self.hit_n {
            return 0.0;
        }
        // Thunder does not decay cleanly: the gain is a smoothed random walk
        // with occasional swells, riding a long exponential.
        if self.n % self.rmb_step == 0 {
            self.rmb_tgt = if self.rng.chance(0.18) {
                self.rng.range(1.0, 1.8)
            } else {
                self.rng.range(0.12, 0.9)
            };
        }
        self.rmb_g += (self.rmb_tgt - self.rmb_g) * self.rmb_smooth;
        // Short fade-in so the rumble emerges from behind the crack. The rise is
        // per *second*, not per sample, or thunder arrives four times faster at
        // 192 kHz than at 44.1 kHz.
        if self.rmb_env < 1.0 {
            self.rmb_env += self.rmb_rise;
        }
        self.rmb_env *= self.rmb_k;
        // Two one-poles and a bandpass, all fixed in Hz: rate-compensated.
        let noise = self.rng.bipolar() * self.nz_g;
        let dark = self.rmb_lp2.process(self.rmb_lp1.process(noise));
        let boom = self.rmb_bp.process(noise);
        (dark * 2.4 + boom * 0.9) * self.rmb_g * self.rmb_env * self.rmb_amp
    }

    #[inline]
    fn tail_step(&mut self, input: f32) -> f32 {
        if self.tail_amp <= 0.0 {
            return 0.0;
        }
        let mut s = [0.0f32; FDN_N];
        for i in 0..FDN_N {
            let v = self.fdn[i].read(self.fdn_d[i]);
            s[i] = self.fdn_damp[i].process(v) * self.fdn_g[i];
        }
        // Householder mixing: orthogonal, so the matrix alone is lossless and
        // the decay is set entirely by fdn_g and the damping filters.
        let m = 0.5 * (s[0] + s[1] + s[2] + s[3]);
        const INJ: [f32; FDN_N] = [0.5, -0.5, 0.5, -0.5];
        for i in 0..FDN_N {
            self.fdn[i].write(input * INJ[i] + s[i] - m);
        }
        let out = (s[0] - s[1] + s[2] - s[3]) * 0.5;
        self.tail_hp.process(out) * self.tail_amp
    }

    // -- audio -----------------------------------------------------------

    /// Renders one mono sample. Allocation-free, lock-free and panic-free.
    pub fn render(&mut self, p: &ImpactParams) -> f32 {
        if !self.active {
            return 0.0;
        }
        let n = self.n;
        if n & (CTL_DIV - 1) == 0 {
            self.control(p);
        }

        let l_sub = lv(p.sub_level);
        let l_body = lv(p.body_level);
        let l_tr = lv(p.transient_level);
        let l_tail = lv(p.tail_level);
        let l_met = lv(p.metal_level);

        let mut core = self.sub_step() * l_sub;
        core += self.body_step() * l_body;
        core += self.braam_step() * l_body;
        core += self.metal_step() * l_met;
        core += self.grain_step() * l_met;
        core += self.trans_step() * l_tr;
        core += self.sweep_step() * l_tr;
        core += self.rumble_step() * l_tail;

        let dry = saturate(core, self.dr_g, self.dr_mk);
        let tail = self.tail_step(dry * self.tail_send) * l_tail;

        let voice = dry + tail;
        let mut out = voice * self.gain * lv(p.level);

        // Cosine-free linear fade over the last 60 ms so the hard lifetime cap
        // can never produce a click.
        let left = self.life_n.saturating_sub(n);
        if left < self.fade_n {
            out *= left as f32 / self.fade_n as f32;
        }

        // `voice` is tested as well as `out`: with `level` at zero a non-finite
        // internal state would multiply to a NaN that the `out` test still
        // catches, but with `level` merely tiny it could round to a finite
        // sample and slip past. The guard has to see the signal itself.
        if !out.is_finite() || !voice.is_finite() {
            self.nonfinite = self.nonfinite.saturating_add(1);
            self.active = false;
            return 0.0;
        }
        out = limit(out);

        // Envelope follower with a 100 ms release frees the voice once the tail
        // is inaudible (-94 dBFS), well before the hard cap.
        //
        // It watches the signal *before* the output gain deliberately. Reading
        // the post-gain sample would make how long a boom rings depend on where
        // the level control sits: a `level` of 0.05 cut a Trailer Boom from
        // 5.0 s to 3.4 s, and any make-up gain downstream would have exposed the
        // truncation. Lifetime is a property of the hit, not of its volume.
        let a = voice.abs();
        self.follow = if a > self.follow {
            a
        } else {
            self.follow + (a - self.follow) * self.rel_k
        };
        self.n = n.wrapping_add(1);
        if self.n >= self.life_n || (self.n > self.min_n && self.follow < 2.0e-5) {
            self.active = false;
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::magnitude_spectrum;

    const SR: f32 = 48_000.0;

    fn render_n(kind: ImpactKind, n: usize, sr: f32, seed: u64) -> Vec<f32> {
        let p = ImpactParams {
            kind,
            ..Default::default()
        };
        render_p(&p, n, sr, seed, REF_HZ, 1.0)
    }

    fn render_p(p: &ImpactParams, n: usize, sr: f32, seed: u64, freq: f32, vel: f32) -> Vec<f32> {
        let mut v = ImpactVoice::new(sr);
        let mut rng = Rng::new(seed);
        v.note_on(freq, vel, p, &mut rng);
        let out: Vec<f32> = (0..n).map(|_| v.render(p)).collect();
        assert_eq!(
            v.nonfinite,
            0,
            "{}: hit the non-finite guard",
            p.kind.name()
        );
        out
    }

    fn peak(b: &[f32]) -> f32 {
        b.iter().fold(0.0f32, |m, &x| m.max(x.abs()))
    }

    fn rms(b: &[f32]) -> f32 {
        if b.is_empty() {
            return 0.0;
        }
        (b.iter().map(|x| x * x).sum::<f32>() / b.len() as f32).sqrt()
    }

    /// Energy in a frequency band, from a power-of-two slice of the signal.
    fn band_energy(sig: &[f32], sr: f32, lo: f32, hi: f32) -> f32 {
        let n = sig.len();
        assert!(n.is_power_of_two());
        let mag = magnitude_spectrum(sig);
        let bw = sr / n as f32;
        mag.iter()
            .enumerate()
            .filter(|(k, _)| {
                let f = *k as f32 * bw;
                f >= lo && f < hi
            })
            .map(|(_, m)| m * m)
            .sum()
    }

    #[test]
    fn every_kind_is_audible() {
        for &kind in ImpactKind::ALL {
            for (i, &note) in [24.0f32, 36.0, 48.0, 60.0].iter().enumerate() {
                let f = crate::note::note_to_hz(note);
                let p = ImpactParams {
                    kind,
                    ..Default::default()
                };
                let buf = render_p(&p, (SR * 2.5) as usize, SR, 0xB00B + i as u64, f, 1.0);
                let pk = peak(&buf);
                assert!(
                    pk > 0.02,
                    "{} at note {} is near-silent: peak {}",
                    kind.name(),
                    note,
                    pk
                );
                assert!(
                    pk <= 1.5,
                    "{} at note {} exceeds the bound: peak {}",
                    kind.name(),
                    note,
                    pk
                );
                assert!(
                    buf.iter().all(|x| x.is_finite()),
                    "{} produced a non-finite sample",
                    kind.name()
                );
                // A showpiece impact should be genuinely loud, not merely audible.
                assert!(
                    pk > 0.25,
                    "{} at note {} is too quiet for an impact: peak {}",
                    kind.name(),
                    note,
                    pk
                );
            }
        }
    }

    #[test]
    fn bounded_and_finite_at_44k_and_96k() {
        for &sr in &[44_100.0f32, 96_000.0] {
            for &kind in ImpactKind::ALL {
                let p = ImpactParams {
                    kind,
                    ..Default::default()
                };
                let buf = render_p(&p, (sr * 2.0) as usize, sr, 0xFEED, REF_HZ, 1.0);
                assert!(
                    buf.iter().all(|x| x.is_finite()),
                    "{} @ {} Hz: non-finite",
                    kind.name(),
                    sr
                );
                let pk = peak(&buf);
                assert!(pk <= 1.5, "{} @ {} Hz: peak {}", kind.name(), sr, pk);
                assert!(pk > 0.02, "{} @ {} Hz: silent ({})", kind.name(), sr, pk);
            }
        }
    }

    /// The worst case the spec calls out: every layer maxed, maximum drive,
    /// maximum output level, velocity 1.0, at both extremes of the rate range.
    #[test]
    fn worst_case_stack_respects_the_bound() {
        for &sr in &[44_100.0f32, 192_000.0] {
            for &kind in ImpactKind::ALL {
                let p = ImpactParams {
                    kind,
                    sub_level: 4.0,
                    body_level: 4.0,
                    transient_level: 4.0,
                    tail_level: 4.0,
                    metal_level: 4.0,
                    sub_sweep: 2.0,
                    sub_time: 4.0,
                    length: 3.0,
                    drive: 1.0,
                    brightness: 1.0,
                    humanize: 1.0,
                    level: 4.0,
                };
                for &f in &[20.0f32, 65.4, 1000.0, 8000.0] {
                    let buf = render_p(&p, (sr * 0.6) as usize, sr, 0xDEAD, f, 1.0);
                    let pk = peak(&buf);
                    assert!(
                        pk <= 1.5,
                        "{} @ {} Hz SR, {} Hz note: peak {}",
                        kind.name(),
                        sr,
                        f,
                        pk
                    );
                    assert!(buf.iter().all(|x| x.is_finite()));
                }
            }
        }
    }

    /// Stated maximum: no voice may still be active 8.05 seconds after
    /// `note_on`, even with the length control at its maximum.
    #[test]
    fn every_voice_goes_inactive_within_eight_seconds() {
        let sr = 44_100.0f32;
        for &kind in ImpactKind::ALL {
            let p = ImpactParams {
                kind,
                length: 3.0,
                ..Default::default()
            };
            let mut v = ImpactVoice::new(sr);
            let mut rng = Rng::new(11);
            v.note_on(REF_HZ, 1.0, &p, &mut rng);
            let n = (sr * 8.05) as usize;
            for _ in 0..n {
                v.render(&p);
            }
            assert!(
                !v.is_active(),
                "{} was still active after 8.05 s",
                kind.name()
            );
            assert_eq!(v.nonfinite, 0);

            // With the default length the envelope follower - not the hard cap -
            // must be what frees the voice, or a stack of impacts would hold
            // polyphony hostage for eight seconds each.
            let d = ImpactParams {
                kind,
                ..Default::default()
            };
            let mut v2 = ImpactVoice::new(sr);
            let mut rng2 = Rng::new(12);
            v2.note_on(REF_HZ, 1.0, &d, &mut rng2);
            let mut held = 0usize;
            while v2.is_active() && held < (sr * 9.0) as usize {
                v2.render(&d);
                held += 1;
            }
            let secs = held as f32 / sr;
            assert!(
                secs < 7.9,
                "{} never went quiet on its own ({:.2} s)",
                kind.name(),
                secs
            );
            assert!(
                secs > 0.3,
                "{} freed suspiciously early ({:.2} s)",
                kind.name(),
                secs
            );
        }
    }

    #[test]
    fn note_off_does_not_cut_the_tail() {
        let p = ImpactParams {
            kind: ImpactKind::TrailerBoom,
            ..Default::default()
        };
        let mut v = ImpactVoice::new(SR);
        let mut rng = Rng::new(3);
        v.note_on(REF_HZ, 1.0, &p, &mut rng);
        for _ in 0..(SR * 0.05) as usize {
            v.render(&p);
        }
        v.note_off();
        let after: Vec<f32> = (0..(SR * 1.0) as usize).map(|_| v.render(&p)).collect();
        assert!(
            rms(&after) > 0.01,
            "note_off truncated the boom: rms {}",
            rms(&after)
        );
        assert!(v.is_active());
    }

    #[test]
    fn repeated_hits_differ() {
        // One shared RNG stream, as the engine would use: consecutive hits must
        // not be sample-identical, or the module machine-guns.
        for &kind in ImpactKind::ALL {
            let p = ImpactParams {
                kind,
                ..Default::default()
            };
            let mut v = ImpactVoice::new(SR);
            let mut rng = Rng::new(0xA11CE_u64);
            let n = (SR * 0.6) as usize;
            let mut hits: Vec<Vec<f32>> = Vec::new();
            for _ in 0..3 {
                v.note_on(REF_HZ, 1.0, &p, &mut rng);
                hits.push((0..n).map(|_| v.render(&p)).collect());
            }
            for i in 0..3 {
                for j in (i + 1)..3 {
                    let diff: f32 = hits[i]
                        .iter()
                        .zip(hits[j].iter())
                        .map(|(a, b)| (a - b).abs())
                        .sum::<f32>()
                        / n as f32;
                    let level = rms(&hits[i]).max(1.0e-6);
                    assert!(
                        diff > 0.02 * level,
                        "{}: hits {} and {} are near-identical (mean |diff| {} vs rms {})",
                        kind.name(),
                        i,
                        j,
                        diff,
                        level
                    );
                }
            }
        }
    }

    #[test]
    fn note_on_fully_reinitialises_a_stolen_voice() {
        // Steal a long doomsday hit with a short stab and confirm the result is
        // identical to firing that stab into a fresh voice.
        let long = ImpactParams {
            kind: ImpactKind::DoomsdayHit,
            ..Default::default()
        };
        let short = ImpactParams {
            kind: ImpactKind::CinematicStab,
            humanize: 0.0,
            ..Default::default()
        };
        let n = (SR * 0.5) as usize;

        let mut a = ImpactVoice::new(SR);
        let mut ra = Rng::new(99);
        a.note_on(REF_HZ, 1.0, &long, &mut ra);
        for _ in 0..(SR * 0.4) as usize {
            a.render(&long);
        }
        let mut seeded = Rng::new(7);
        a.note_on(REF_HZ, 1.0, &short, &mut seeded);
        let stolen: Vec<f32> = (0..n).map(|_| a.render(&short)).collect();

        let mut b = ImpactVoice::new(SR);
        let mut seeded2 = Rng::new(7);
        b.note_on(REF_HZ, 1.0, &short, &mut seeded2);
        let fresh: Vec<f32> = (0..n).map(|_| b.render(&short)).collect();

        let err = stolen
            .iter()
            .zip(fresh.iter())
            .fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
        assert!(
            err < 1.0e-6,
            "stolen voice carried state over: max err {}",
            err
        );
    }

    /// The defining property of the sub layer: the dominant partial must be
    /// measurably lower late in the hit than at the start.
    #[test]
    fn sub_layer_sweeps_downward() {
        let win = 8192usize;
        let bw = SR / win as f32;
        for &kind in &[
            ImpactKind::SubDrop,
            ImpactKind::TrailerBoom,
            ImpactKind::DoomsdayHit,
            ImpactKind::TaikoHit,
        ] {
            // Solo the sub so the measurement is unambiguous.
            let p = ImpactParams {
                kind,
                body_level: 0.0,
                transient_level: 0.0,
                tail_level: 0.0,
                metal_level: 0.0,
                humanize: 0.0,
                ..Default::default()
            };
            let buf = render_p(&p, (SR * 1.6) as usize, SR, 5, REF_HZ, 1.0);
            let early = &buf[0..win];
            let late_start = (SR * 1.0) as usize;
            let late = &buf[late_start..late_start + win];

            let dom = |s: &[f32]| {
                let mag = magnitude_spectrum(s);
                let mut best = 1usize;
                let mut bv = 0.0f32;
                for (k, &m) in mag.iter().enumerate().skip(1) {
                    if m > bv {
                        bv = m;
                        best = k;
                    }
                }
                best as f32 * bw
            };
            let f0 = dom(early);
            let f1 = dom(late);
            assert!(
                f0 > f1 * 1.25,
                "{}: sub did not sweep down ({:.1} Hz early -> {:.1} Hz late)",
                kind.name(),
                f0,
                f1
            );
            assert!(
                f1 < 70.0,
                "{}: sub settled too high ({:.1} Hz)",
                kind.name(),
                f1
            );
        }
    }

    /// An impact is defined by its low end. Every weight-bearing Kind must have
    /// far more energy below 200 Hz than above 2 kHz — that is precisely what
    /// separates a boom from a crash. Measured from the moment of impact, so a
    /// bright run-up gesture does not pollute the reading.
    #[test]
    fn impacts_are_low_heavy() {
        let n = 32_768usize; // 0.68 s at 48 kHz
        for &kind in &[
            ImpactKind::TrailerBoom,
            ImpactKind::SubDrop,
            ImpactKind::Braam,
            ImpactKind::CinematicStab,
            ImpactKind::DistortedSlam,
            ImpactKind::TaikoHit,
            ImpactKind::ConcreteSlam,
            ImpactKind::ThunderCrack,
            ImpactKind::DoomsdayHit,
            ImpactKind::ImpactStack,
        ] {
            let hit = (kind.recipe().pre * SR) as usize;
            let raw = render_n(kind, hit + n, SR, 0x10AD);
            let buf = &raw[hit..hit + n];
            let low = band_energy(buf, SR, 20.0, 200.0);
            let high = band_energy(buf, SR, 2000.0, 20_000.0);
            assert!(
                low > high * 6.0,
                "{}: not low-heavy enough (low {:.3e} vs high {:.3e})",
                kind.name(),
                low,
                high
            );
        }
    }

    const SIG_N: usize = 8;

    /// Cheap signature: three time-domain RMS windows, four normalised
    /// frequency bands, and the roughness of the tail envelope (which is what
    /// tells a stochastic rumble apart from a smooth exponential decay). No two
    /// Kinds may collapse onto the same point.
    fn signature(kind: ImpactKind) -> [f32; SIG_N] {
        let n = 65_536usize; // 1.37 s at 48 kHz
        let buf = render_n(kind, n, SR, 0x5165);
        let a = rms(&buf[0..(SR * 0.02) as usize]);
        let b = rms(&buf[(SR * 0.02) as usize..(SR * 0.2) as usize]);
        let c = rms(&buf[(SR * 0.6) as usize..]);
        let tot = a + b + c + 1.0e-9;

        let e1 = band_energy(&buf, SR, 20.0, 120.0);
        let e2 = band_energy(&buf, SR, 120.0, 600.0);
        let e3 = band_energy(&buf, SR, 600.0, 3000.0);
        let e4 = band_energy(&buf, SR, 3000.0, 20_000.0);
        let et = e1 + e2 + e3 + e4 + 1.0e-12;

        // Envelope roughness: the spread of successive short-window RMS values
        // once the decay trend is divided out.
        let start = (SR * 0.3) as usize;
        let w = ((n - start) / 20).max(1);
        let mut prev = rms(&buf[start..start + w]).max(1.0e-9);
        let mut rough = 0.0f32;
        for i in 1..20 {
            let cur = rms(&buf[start + i * w..start + (i + 1) * w]).max(1.0e-9);
            rough += (cur / prev).ln().abs();
            prev = cur;
        }
        rough = (rough / 19.0).min(1.0);

        [
            a / tot,
            b / tot,
            c / tot,
            e1 / et,
            e2 / et,
            e3 / et,
            e4 / et,
            rough,
        ]
    }

    #[test]
    fn kinds_are_distinct() {
        let sigs: Vec<[f32; SIG_N]> = ImpactKind::ALL.iter().map(|&k| signature(k)).collect();
        let mut worst = f32::MAX;
        let mut worst_pair = (0usize, 0usize);
        for i in 0..sigs.len() {
            for j in (i + 1)..sigs.len() {
                let d: f32 = (0..SIG_N).map(|k| (sigs[i][k] - sigs[j][k]).abs()).sum();
                if d < worst {
                    worst = d;
                    worst_pair = (i, j);
                }
            }
        }
        assert!(
            worst > 0.05,
            "{} and {} are too similar: L1 signature distance {}",
            ImpactKind::ALL[worst_pair.0].name(),
            ImpactKind::ALL[worst_pair.1].name(),
            worst
        );
    }

    #[test]
    fn run_up_kinds_hit_late() {
        // Whoosh, reverse and riser must all be quieter during their run-up
        // than at the impact itself, or the gesture reads backwards.
        for &kind in &[
            ImpactKind::WhooshImpact,
            ImpactKind::ReverseImpact,
            ImpactKind::RiserImpact,
        ] {
            let rec = kind.recipe();
            let hit = (rec.pre * SR) as usize;
            let buf = render_n(kind, hit + (SR * 0.5) as usize, SR, 0x21);
            let before = peak(&buf[0..hit / 2]);
            let after = peak(&buf[hit..]);
            assert!(
                after > before * 1.5,
                "{}: run-up ({}) is not quieter than the hit ({})",
                kind.name(),
                before,
                after
            );
        }
    }

    #[test]
    fn params_survive_garbage() {
        let p = ImpactParams {
            kind: ImpactKind::ImpactStack,
            sub_level: f32::NAN,
            body_level: f32::INFINITY,
            transient_level: -5.0,
            tail_level: 1.0e9,
            metal_level: f32::NEG_INFINITY,
            sub_sweep: f32::NAN,
            sub_time: 0.0,
            length: f32::NAN,
            drive: f32::INFINITY,
            brightness: f32::NAN,
            humanize: -1.0,
            level: f32::NAN,
        };
        let buf = render_p(&p, (SR * 1.0) as usize, SR, 1, f32::NAN, f32::NAN);
        assert!(buf.iter().all(|x| x.is_finite()));
        assert!(peak(&buf) <= 1.5);
    }

    /// A run-up must not consume the strike. The body's pitch drop, the braam's
    /// filter opening and its pitch swell are all advanced at control rate; if
    /// they are not gated on the hit they have already relaxed to their resting
    /// values by the time the impact layers unmute, and the modelling that
    /// makes a taiko a taiko and a braam a braam is silently dead.
    #[test]
    fn run_up_does_not_consume_the_strike() {
        for &kind in ImpactKind::ALL {
            let rec = kind.recipe();
            let p = ImpactParams {
                kind,
                ..Default::default()
            };
            let mut v = ImpactVoice::new(SR);
            let mut rng = Rng::new(7);
            v.note_on(REF_HZ, 1.0, &p, &mut rng);
            for _ in 0..(rec.pre * SR) as usize {
                v.render(&p);
            }
            if rec.body_drop > 0.001 {
                // At the hit the head must still be stretched essentially the
                // full nominal amount.
                let want = 1.0 + rec.body_drop;
                assert!(
                    (v.body_pitch - want).abs() < 0.02 * want,
                    "{}: body pitch drop was spent during the {:.2} s run-up \
                     (pitch {:.4} at the hit, expected {:.4})",
                    kind.name(),
                    rec.pre,
                    v.body_pitch,
                    want
                );
            }
            if rec.braam > 0.0 {
                assert!(
                    v.br_open < 0.02,
                    "{}: braam filter was already {:.0}% open at the hit",
                    kind.name(),
                    v.br_open * 100.0
                );
                assert!(
                    v.br_pitch < 0.985,
                    "{}: braam pitch swell was spent before the hit ({:.4})",
                    kind.name(),
                    v.br_pitch
                );
            }
        }
    }

    /// The same hit must have the same level at every sample rate. Noise driven
    /// through a filter of fixed Hz bandwidth is the classic way to get this
    /// wrong: its power scales with `bandwidth / (sr/2)`, so an uncompensated
    /// whoosh or rumble loses 3 dB every time the rate doubles.
    #[test]
    fn level_is_sample_rate_independent() {
        for &kind in ImpactKind::ALL {
            let mut r = [0.0f32; 3];
            for (i, &sr) in [44_100.0f32, 96_000.0, 192_000.0].iter().enumerate() {
                let p = ImpactParams {
                    kind,
                    humanize: 0.0,
                    ..Default::default()
                };
                let buf = render_p(&p, (sr * 3.0) as usize, sr, 7, REF_HZ, 1.0);
                r[i] = rms(&buf);
            }
            for i in 1..3 {
                let ratio = r[i] / r[0].max(1.0e-9);
                assert!(
                    (0.88..1.14).contains(&ratio),
                    "{}: level moves with the sample rate ({:.5} at 44.1 k vs {:.5}, ratio {:.3})",
                    kind.name(),
                    r[0],
                    r[i],
                    ratio
                );
            }
        }
    }

    /// The soloed noise layers, which is where a rate dependency actually hides:
    /// the whoosh/riser/reverse gesture and the thunder rumble. These are the
    /// layers that were 5 dB quieter at 192 kHz before the `SR_REF` correction.
    ///
    /// The tolerance is ±15 %, not ±1 %. A bandpass fed white noise keeps a
    /// little more of its 6 dB/oct skirt as the band widens, which is an
    /// irreducible few percent per octave; the failure this guards against is
    /// the missing correction entirely, which is a factor of 1.8. Averaging
    /// over seeds keeps the stochastic rumble from making the test flaky.
    #[test]
    fn noise_layers_hold_their_level_across_rates() {
        // (kind, which level control solos the noise layer)
        let cases: [(ImpactKind, u8); 5] = [
            (ImpactKind::WhooshImpact, 2),
            (ImpactKind::ReverseImpact, 2),
            (ImpactKind::RiserImpact, 2),
            (ImpactKind::ThunderCrack, 3),
            (ImpactKind::ImpactStack, 3),
        ];
        for (kind, which) in cases {
            let mut r = [0.0f32; 2];
            for (i, &sr) in [44_100.0f32, 192_000.0].iter().enumerate() {
                let mut p = ImpactParams {
                    kind,
                    sub_level: 0.0,
                    body_level: 0.0,
                    transient_level: 0.0,
                    tail_level: 0.0,
                    metal_level: 0.0,
                    humanize: 0.0,
                    drive: 0.0,
                    ..Default::default()
                };
                match which {
                    2 => p.transient_level = 1.0,
                    _ => p.tail_level = 1.0,
                }
                let mut acc = 0.0f32;
                for s in 0..8u64 {
                    let buf = render_p(&p, (sr * 3.0) as usize, sr, s * 7919 + 3, REF_HZ, 1.0);
                    acc += rms(&buf);
                }
                r[i] = acc / 8.0;
            }
            let ratio = r[1] / r[0].max(1.0e-9);
            assert!(
                (0.85..1.18).contains(&ratio),
                "{}: noise layer level moves with the rate ({:.6} at 44.1 k, {:.6} at 192 k)",
                kind.name(),
                r[0],
                r[1]
            );
        }
    }

    /// How long a hit rings must be a property of the hit, not of the output
    /// gain. A follower reading the post-gain sample cuts the tail short as soon
    /// as the level control comes down.
    #[test]
    fn lifetime_does_not_depend_on_output_level() {
        for &kind in ImpactKind::ALL {
            let mut secs = [0.0f32; 3];
            for (i, &lvl) in [1.0f32, 0.25, 0.05].iter().enumerate() {
                let p = ImpactParams {
                    kind,
                    level: lvl,
                    ..Default::default()
                };
                let mut v = ImpactVoice::new(SR);
                let mut rng = Rng::new(4242);
                v.note_on(REF_HZ, 1.0, &p, &mut rng);
                let mut held = 0usize;
                while v.is_active() && held < (SR * 9.0) as usize {
                    v.render(&p);
                    held += 1;
                }
                secs[i] = held as f32 / SR;
            }
            for i in 1..3 {
                assert!(
                    secs[i] > secs[0] * 0.97,
                    "{}: turning the level down truncated the tail ({:.2} s at 1.0, {:.2} s at lower)",
                    kind.name(),
                    secs[0],
                    secs[i]
                );
            }
        }
    }

    /// Every Kind's sub sweeps downward, not just the four that get the full
    /// spectral treatment above.
    #[test]
    fn every_sub_sweeps_downward() {
        let win = 8192usize;
        let bw = SR / win as f32;
        for &kind in ImpactKind::ALL {
            let rec = kind.recipe();
            let hit = (rec.pre * SR) as usize;
            let p = ImpactParams {
                kind,
                body_level: 0.0,
                transient_level: 0.0,
                tail_level: 0.0,
                metal_level: 0.0,
                humanize: 0.0,
                ..Default::default()
            };
            let buf = render_p(&p, hit + (SR * 1.6) as usize, SR, 5, REF_HZ, 1.0);
            let dom = |s: &[f32]| {
                let mag = magnitude_spectrum(s);
                let mut best = 1usize;
                let mut bv = 0.0f32;
                for (k, &m) in mag.iter().enumerate().skip(1) {
                    if m > bv {
                        bv = m;
                        best = k;
                    }
                }
                best as f32 * bw
            };
            let f0 = dom(&buf[hit..hit + win]);
            let ls = hit + (SR * 1.0) as usize;
            let f1 = dom(&buf[ls..ls + win]);
            assert!(
                f0 > f1 * 1.15,
                "{}: sub does not fall ({:.1} Hz -> {:.1} Hz)",
                kind.name(),
                f0,
                f1
            );
        }
    }

    /// The whole life of the worst case, not just the first 600 ms: the tail is
    /// a feedback network with a T60 of up to eight seconds, so a gain error in
    /// it would only show up long after the short bound tests have stopped
    /// looking. Also proves no voice can leak past its hard cap.
    #[test]
    fn worst_case_survives_its_entire_life() {
        for &sr in &[44_100.0f32, 192_000.0] {
            for &kind in ImpactKind::ALL {
                let p = ImpactParams {
                    kind,
                    sub_level: 4.0,
                    body_level: 4.0,
                    transient_level: 4.0,
                    tail_level: 4.0,
                    metal_level: 4.0,
                    sub_sweep: 2.0,
                    sub_time: 4.0,
                    length: 3.0,
                    drive: 1.0,
                    brightness: 1.0,
                    humanize: 1.0,
                    level: 4.0,
                };
                let mut v = ImpactVoice::new(sr);
                let mut rng = Rng::new(0xC0FFEE);
                v.note_on(20.0, 1.0, &p, &mut rng);
                let mut pk = 0.0f32;
                for _ in 0..(sr * 8.2) as usize {
                    let s = v.render(&p);
                    assert!(s.is_finite(), "{} @ {}: non-finite", kind.name(), sr);
                    pk = pk.max(s.abs());
                }
                assert_eq!(
                    v.nonfinite,
                    0,
                    "{} @ {}: tripped the guard",
                    kind.name(),
                    sr
                );
                assert!(pk <= 1.5, "{} @ {}: peak {}", kind.name(), sr, pk);
                assert!(!v.is_active(), "{} @ {}: voice leak", kind.name(), sr);
            }
        }
    }

    /// Retriggering at arbitrary offsets, including mid-run-up and mid-tail,
    /// must never produce a non-finite sample or break the bound.
    #[test]
    fn retrigger_storm_stays_clean() {
        let mut rng = Rng::new(0xBEEF);
        for &kind in ImpactKind::ALL {
            let p = ImpactParams {
                kind,
                ..Default::default()
            };
            let mut v = ImpactVoice::new(SR);
            for _ in 0..25 {
                v.note_on(
                    REF_HZ * rng.range(0.3, 6.0),
                    rng.range(0.0, 1.0),
                    &p,
                    &mut rng,
                );
                for _ in 0..(rng.below(4000) + 1) {
                    let s = v.render(&p);
                    assert!(s.is_finite() && s.abs() <= 1.5, "{}: {}", kind.name(), s);
                }
            }
            assert_eq!(v.nonfinite, 0, "{}", kind.name());
        }
    }

    #[test]
    fn serde_roundtrip() {
        let p = ImpactParams {
            kind: ImpactKind::AnvilStrike,
            ..Default::default()
        };
        let s = serde_json::to_string(&p).expect("serialize");
        let back: ImpactParams = serde_json::from_str(&s).expect("deserialize");
        assert_eq!(back.kind, ImpactKind::AnvilStrike);
    }

    #[test]
    fn every_kind_has_metadata() {
        for &k in ImpactKind::ALL {
            assert!(!k.name().is_empty());
            assert!(k.description().len() > 20, "{}", k.name());
        }
        assert_eq!(ImpactKind::ALL.len(), 18);
    }
}
