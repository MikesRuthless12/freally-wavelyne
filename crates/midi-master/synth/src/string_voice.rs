//! Plucked-string voices built on an extended plucked-string digital waveguide (a delay loop with a filter in it).
//!
//! A wavetable through a filter cannot sound like a plucked string, because the
//! defining features of a string are *not* in its steady spectrum: they are the
//! per-partial decay rates, the comb notches left by where you plucked it, and
//! the fixed resonances of the box the string is bolted to. This module models
//! all three directly.
//!
//! Per string:
//!   1. A fractional-delay line of `sample_rate / f0` samples is the string.
//!      Fractional delay is mandatory — integer-only delay detunes by tens of
//!      cents at high pitches, which is the classic way to get this wrong.
//!   2. A one-pole low-pass in the feedback path is the string's frequency-
//!      dependent loss. High partials see more attenuation per round trip and
//!      die first, exactly as on a real string.
//!   3. The line is loaded with the *velocity wave* of a plucked string: the
//!      derivative of the triangular initial displacement, which is a rectangle
//!      whose duty cycle is the pluck position. Its Fourier series is
//!      `sin(n*pi*pos)/n` — a 1/n rolloff with a null on every (1/pos)-th
//!      harmonic. That comb is why a bridge pluck is twangy and a neck pluck is
//!      mellow, and it comes out of the physics for free.
//!   4. The corner of that rectangle is rounded by a smoothing pass whose width
//!      is the pick contact area, which narrows with velocity. Harder playing is
//!      therefore brighter, not merely louder.
//!
//! Downstream, a `BodyFilter` imposes the instrument's fixed resonances (guitar
//! Helmholtz air mode near 100 Hz, top plate near 200 Hz, banjo head near
//! 300 Hz...). These do not track the played pitch — that is the whole point.
//!
//! Stability: every element of the feedback loop has sup-norm gain <= 1 (a
//! one-pole with non-negative coefficients summing to one, a linear-interpolated
//! read which is a convex combination, and an asymmetric clipper with
//! `|f(x)| <= |x|`), and the loop gain is clamped strictly below 1. The state is
//! therefore contracting at every pitch from 20 Hz to 8 kHz and every rate from
//! 44.1 kHz to 192 kHz.

use crate::note::cents_to_ratio;
use crate::resonator::{BodyFilter, BodyPeak, DelayLine, Mode, OnePole};
use crate::rng::Rng;
use core::f32::consts::PI;

/// Lowest pitch the delay lines are sized for.
const MIN_FREQ: f32 = 20.0;
/// Highest pitch accepted; above this a waveguide has too few samples per period.
const MAX_FREQ: f32 = 8000.0;

/// Sympathetic (tarab) strings of a sitar. Real instruments tune these to the
/// raga and never to the played note, so the frequencies are fixed constants.
const SYMP_FREQS: [f32; 3] = [261.63, 392.00, 523.25];
const SYMP_T60: f32 = 1.6;

// ---------------------------------------------------------------------------
// Kinds
// ---------------------------------------------------------------------------

/// The plucked-string instruments this voice can become.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StringKind {
    AcousticGuitar,
    NylonGuitar,
    ElectricGuitar,
    MutedGuitar,
    Harp,
    Koto,
    Sitar,
    Banjo,
    Mandolin,
    Ukulele,
    Dulcimer,
    UprightBass,
    Bass,
}

impl StringKind {
    /// Every variant, in table order.
    pub const ALL: &'static [StringKind] = &[
        StringKind::AcousticGuitar,
        StringKind::NylonGuitar,
        StringKind::ElectricGuitar,
        StringKind::MutedGuitar,
        StringKind::Harp,
        StringKind::Koto,
        StringKind::Sitar,
        StringKind::Banjo,
        StringKind::Mandolin,
        StringKind::Ukulele,
        StringKind::Dulcimer,
        StringKind::UprightBass,
        StringKind::Bass,
    ];

    /// Display name.
    pub fn name(&self) -> &'static str {
        self.traits().name
    }

    /// Index into `ALL` / `TRAITS`.
    #[inline]
    fn index(self) -> usize {
        match self {
            StringKind::AcousticGuitar => 0,
            StringKind::NylonGuitar => 1,
            StringKind::ElectricGuitar => 2,
            StringKind::MutedGuitar => 3,
            StringKind::Harp => 4,
            StringKind::Koto => 5,
            StringKind::Sitar => 6,
            StringKind::Banjo => 7,
            StringKind::Mandolin => 8,
            StringKind::Ukulele => 9,
            StringKind::Dulcimer => 10,
            StringKind::UprightBass => 11,
            StringKind::Bass => 12,
        }
    }

    #[inline]
    fn traits(self) -> &'static Traits {
        &TRAITS[self.index()]
    }
}

// ---------------------------------------------------------------------------
// Per-instrument physical constants
// ---------------------------------------------------------------------------

/// Everything that distinguishes one plucked instrument from another.
struct Traits {
    name: &'static str,
    /// T60 of the fundamental at 220 Hz, in seconds.
    decay: f32,
    /// Absolute floor for the loop-filter cutoff, Hz. Dominates for low notes.
    bright_hz: f32,
    /// Loop-filter cutoff as a multiple of f0. Dominates for high notes and
    /// keeps the fundamental's own loop loss small so high notes still sustain.
    bright_ratio: f32,
    /// Default pluck position, as a fraction of string length from the bridge.
    pluck: f32,
    /// Excitation smoothing cutoff in multiples of f0 at full velocity — the
    /// inverse of the pick/finger contact width.
    pick_ratio: f32,
    /// Broadband content in the excitation (plectrum scrape, nail, fingertip).
    noise: f32,
    /// Magnetic-pickup position as a fraction of string length (0 = acoustic).
    pickup: f32,
    pickup_depth: f32,
    /// Jawari (buzzing bridge) depth.
    buzz: f32,
    /// Sympathetic-string send.
    sympathetic: f32,
    /// Double-course detune in cents (0 = single string).
    course_cents: f32,
    /// Output attack softening, milliseconds.
    attack_ms: f32,
    /// How much of the signal goes through the body.
    body_mix: f32,
    body: &'static [BodyPeak],
    /// Output trim, calibrated so every kind peaks near the same level.
    level: f32,
}

// Body resonance sets. Frequencies are the measured low-order modes of the real
// instruments: the Helmholtz (air) resonance of the soundbox, the fundamental
// top-plate mode roughly an octave above it, a cross-dipole/back-plate mode, and
// a broad radiation "presence" band from the bridge.

/// Steel-string dreadnought: air ~100 Hz, top plate ~200 Hz, back ~400 Hz.
const BODY_STEEL: &[BodyPeak] = &[
    BodyPeak {
        freq: 100.0,
        q: 7.0,
        gain_db: 9.0,
    },
    BodyPeak {
        freq: 200.0,
        q: 6.0,
        gain_db: 7.0,
    },
    BodyPeak {
        freq: 400.0,
        q: 5.0,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 2600.0,
        q: 1.2,
        gain_db: 3.0,
    },
];

/// Classical/nylon: slightly lower air mode, and a cut up top — nylon strings
/// and a fan-braced cedar/spruce top radiate far less above 3 kHz than steel.
const BODY_NYLON: &[BodyPeak] = &[
    BodyPeak {
        freq: 96.0,
        q: 6.0,
        gain_db: 9.0,
    },
    BodyPeak {
        freq: 195.0,
        q: 5.0,
        gain_db: 7.0,
    },
    BodyPeak {
        freq: 410.0,
        q: 4.0,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 3000.0,
        q: 0.8,
        gain_db: -5.0,
    },
];

/// Solid body: no air cavity at all. The only fixed resonance is the electrical
/// one formed by the pickup inductance and cable capacitance, ~2-3 kHz loaded.
const BODY_ELECTRIC: &[BodyPeak] = &[
    BodyPeak {
        freq: 180.0,
        q: 2.0,
        gain_db: 2.0,
    },
    BodyPeak {
        freq: 3000.0,
        q: 1.8,
        gain_db: 5.0,
    },
];

/// Palm mute: the hand kills the top's radiation, leaving a low thump.
const BODY_MUTED: &[BodyPeak] = &[
    BodyPeak {
        freq: 110.0,
        q: 5.0,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 220.0,
        q: 4.0,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 800.0,
        q: 1.2,
        gain_db: 2.0,
    },
];

/// Concert harp soundbox — large, long, and strongly resonant down low.
const BODY_HARP: &[BodyPeak] = &[
    BodyPeak {
        freq: 100.0,
        q: 6.0,
        gain_db: 8.0,
    },
    BodyPeak {
        freq: 190.0,
        q: 5.0,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 330.0,
        q: 4.0,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 1200.0,
        q: 1.0,
        gain_db: 2.0,
    },
];

/// Koto: a long shallow paulownia box, resonances higher and broader than a guitar.
const BODY_KOTO: &[BodyPeak] = &[
    BodyPeak {
        freq: 130.0,
        q: 5.0,
        gain_db: 7.0,
    },
    BodyPeak {
        freq: 270.0,
        q: 4.0,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 520.0,
        q: 3.0,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 1400.0,
        q: 1.2,
        gain_db: 2.0,
    },
];

/// Sitar: the tumba (gourd) resonator plus the very bright bridge radiation.
const BODY_SITAR: &[BodyPeak] = &[
    BodyPeak {
        freq: 200.0,
        q: 5.0,
        gain_db: 8.0,
    },
    BodyPeak {
        freq: 380.0,
        q: 4.0,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 900.0,
        q: 2.0,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 2800.0,
        q: 1.0,
        gain_db: 4.0,
    },
];

/// Banjo: a tensioned mylar head on an 11" rim behaves like a drum, with its
/// first head mode near 300 Hz and strong higher modes — hence the bark.
const BODY_BANJO: &[BodyPeak] = &[
    BodyPeak {
        freq: 300.0,
        q: 4.0,
        gain_db: 8.0,
    },
    BodyPeak {
        freq: 620.0,
        q: 3.0,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 1100.0,
        q: 2.5,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 2800.0,
        q: 1.0,
        gain_db: 3.0,
    },
];

/// Mandolin: small body, so the air mode sits far higher than a guitar's.
const BODY_MANDOLIN: &[BodyPeak] = &[
    BodyPeak {
        freq: 250.0,
        q: 6.0,
        gain_db: 8.0,
    },
    BodyPeak {
        freq: 500.0,
        q: 5.0,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 1000.0,
        q: 3.0,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 3000.0,
        q: 1.2,
        gain_db: 3.0,
    },
];

/// Soprano ukulele: tiny cavity, Helmholtz resonance around 400 Hz.
const BODY_UKULELE: &[BodyPeak] = &[
    BodyPeak {
        freq: 400.0,
        q: 6.0,
        gain_db: 8.0,
    },
    BodyPeak {
        freq: 800.0,
        q: 4.0,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 2000.0,
        q: 1.5,
        gain_db: 3.0,
    },
];

/// Mountain dulcimer: narrow hourglass box, air mode near 180 Hz.
const BODY_DULCIMER: &[BodyPeak] = &[
    BodyPeak {
        freq: 180.0,
        q: 6.0,
        gain_db: 7.0,
    },
    BodyPeak {
        freq: 350.0,
        q: 5.0,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 700.0,
        q: 3.0,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 2200.0,
        q: 1.2,
        gain_db: 2.0,
    },
];

/// Double bass: a very large box, air mode near 60 Hz and top plate near 100 Hz.
const BODY_UPRIGHT: &[BodyPeak] = &[
    BodyPeak {
        freq: 62.0,
        q: 5.0,
        gain_db: 8.0,
    },
    BodyPeak {
        freq: 100.0,
        q: 5.0,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 180.0,
        q: 4.0,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 350.0,
        q: 2.0,
        gain_db: 2.0,
    },
];

/// Electric bass: solid body again, so only the pickup's resonance and a little
/// low-end weight from the instrument's mass.
const BODY_BASS: &[BodyPeak] = &[
    BodyPeak {
        freq: 80.0,
        q: 3.0,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 1200.0,
        q: 1.2,
        gain_db: 3.0,
    },
];

#[rustfmt::skip]
static TRAITS: [Traits; 13] = [
    Traits { name: "Acoustic Guitar", decay: 3.2,  bright_hz: 3200.0, bright_ratio: 12.0, pluck: 0.13, pick_ratio: 26.0, noise: 0.30, pickup: 0.0,  pickup_depth: 0.0,  buzz: 0.0,  sympathetic: 0.0,  course_cents: 0.0, attack_ms: 0.8, body_mix: 0.90, body: BODY_STEEL,    level: 0.68 },
    Traits { name: "Nylon Guitar",    decay: 2.4,  bright_hz: 1900.0, bright_ratio:  9.0, pluck: 0.18, pick_ratio: 14.0, noise: 0.22, pickup: 0.0,  pickup_depth: 0.0,  buzz: 0.0,  sympathetic: 0.0,  course_cents: 0.0, attack_ms: 2.0, body_mix: 0.90, body: BODY_NYLON,    level: 0.63 },
    Traits { name: "Electric Guitar", decay: 4.5,  bright_hz: 3800.0, bright_ratio: 14.0, pluck: 0.10, pick_ratio: 30.0, noise: 0.25, pickup: 0.17, pickup_depth: 0.55, buzz: 0.0,  sympathetic: 0.0,  course_cents: 0.0, attack_ms: 0.5, body_mix: 0.35, body: BODY_ELECTRIC, level: 0.80 },
    Traits { name: "Muted Guitar",    decay: 0.18, bright_hz:  700.0, bright_ratio:  3.0, pluck: 0.06, pick_ratio:  8.0, noise: 0.20, pickup: 0.14, pickup_depth: 0.35, buzz: 0.0,  sympathetic: 0.0,  course_cents: 0.0, attack_ms: 0.5, body_mix: 0.80, body: BODY_MUTED,    level: 0.91 },
    Traits { name: "Harp",            decay: 5.5,  bright_hz: 2600.0, bright_ratio: 10.0, pluck: 0.25, pick_ratio: 12.0, noise: 0.12, pickup: 0.0,  pickup_depth: 0.0,  buzz: 0.0,  sympathetic: 0.0,  course_cents: 0.0, attack_ms: 4.0, body_mix: 0.90, body: BODY_HARP,     level: 0.56 },
    Traits { name: "Koto",            decay: 2.8,  bright_hz: 2400.0, bright_ratio: 10.0, pluck: 0.10, pick_ratio: 18.0, noise: 0.35, pickup: 0.0,  pickup_depth: 0.0,  buzz: 0.0,  sympathetic: 0.0,  course_cents: 0.0, attack_ms: 8.0, body_mix: 0.95, body: BODY_KOTO,     level: 0.74 },
    Traits { name: "Sitar",           decay: 3.5,  bright_hz: 4200.0, bright_ratio: 16.0, pluck: 0.12, pick_ratio: 34.0, noise: 0.40, pickup: 0.0,  pickup_depth: 0.0,  buzz: 0.55, sympathetic: 0.35, course_cents: 0.0, attack_ms: 0.5, body_mix: 0.90, body: BODY_SITAR,    level: 0.85 },
    Traits { name: "Banjo",           decay: 1.6,  bright_hz: 5000.0, bright_ratio: 18.0, pluck: 0.08, pick_ratio: 34.0, noise: 0.35, pickup: 0.0,  pickup_depth: 0.0,  buzz: 0.0,  sympathetic: 0.0,  course_cents: 0.0, attack_ms: 0.5, body_mix: 0.95, body: BODY_BANJO,    level: 0.65 },
    Traits { name: "Mandolin",        decay: 1.8,  bright_hz: 4000.0, bright_ratio: 14.0, pluck: 0.15, pick_ratio: 30.0, noise: 0.35, pickup: 0.0,  pickup_depth: 0.0,  buzz: 0.0,  sympathetic: 0.0,  course_cents: 7.0, attack_ms: 0.5, body_mix: 0.90, body: BODY_MANDOLIN, level: 0.77 },
    Traits { name: "Ukulele",         decay: 1.4,  bright_hz: 2400.0, bright_ratio: 10.0, pluck: 0.20, pick_ratio: 16.0, noise: 0.20, pickup: 0.0,  pickup_depth: 0.0,  buzz: 0.0,  sympathetic: 0.0,  course_cents: 0.0, attack_ms: 1.5, body_mix: 0.95, body: BODY_UKULELE,  level: 0.64 },
    Traits { name: "Dulcimer",        decay: 2.6,  bright_hz: 3000.0, bright_ratio: 12.0, pluck: 0.15, pick_ratio: 22.0, noise: 0.28, pickup: 0.0,  pickup_depth: 0.0,  buzz: 0.0,  sympathetic: 0.0,  course_cents: 6.0, attack_ms: 0.8, body_mix: 0.90, body: BODY_DULCIMER, level: 0.72 },
    Traits { name: "Upright Bass",    decay: 1.6,  bright_hz:  900.0, bright_ratio:  5.0, pluck: 0.25, pick_ratio:  8.0, noise: 0.35, pickup: 0.0,  pickup_depth: 0.0,  buzz: 0.0,  sympathetic: 0.0,  course_cents: 0.0, attack_ms: 5.0, body_mix: 0.90, body: BODY_UPRIGHT,  level: 0.65 },
    Traits { name: "Bass",            decay: 3.8,  bright_hz: 1500.0, bright_ratio:  7.0, pluck: 0.12, pick_ratio: 16.0, noise: 0.25, pickup: 0.20, pickup_depth: 0.50, buzz: 0.0,  sympathetic: 0.0,  course_cents: 0.0, attack_ms: 1.0, body_mix: 0.30, body: BODY_BASS,     level: 0.80 },
];

// ---------------------------------------------------------------------------
// Params
// ---------------------------------------------------------------------------

/// Player-facing controls. `kind` selects the instrument; the rest are
/// deviations from that instrument's natural behaviour.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct StringParams {
    pub kind: StringKind,
    /// Where the string is plucked, as a fraction of its length from the bridge.
    /// Small values are twangy (bridge), large values are mellow (neck).
    pub pluck_position: f32,
    /// 0.5 keeps the instrument's natural decay; 0 quadruples it, 1 quarters it.
    pub damping: f32,
    /// 0.5 keeps the instrument's natural loop-filter cutoff; 0..1 scales it
    /// over two octaves either way.
    pub brightness: f32,
    /// 0 = flesh/soft, 1 = hard plectrum. Widens or narrows the excitation.
    pub pick_hardness: f32,
    /// Amount of the second string of a double course. Only kinds that actually
    /// have courses (mandolin, dulcimer) respond to this.
    pub double_course: f32,
    /// Multiplier on the kind's natural course detune.
    pub course_detune: f32,
    /// Dry/body blend, scaled by the kind's own body mix.
    pub body: f32,
    /// Hand-damping time after note-off, seconds.
    pub release: f32,
    /// Per-note randomisation, so repeated notes do not machine-gun.
    pub variation: f32,
    /// Output trim.
    pub level: f32,
}

impl Default for StringParams {
    fn default() -> Self {
        StringParams::for_kind(StringKind::AcousticGuitar)
    }
}

impl StringParams {
    /// Params pre-set to idiomatic values for one instrument.
    pub fn for_kind(kind: StringKind) -> Self {
        // ⚠ **The guitars measured 696 against a reference 1,414** — half the
        // centroid, which is a pick that never bites and a top end damped
        // before it sounds. Raised for the plucked guitars the reference
        // covers; everything else keeps what it had.
        let guitar = matches!(
            kind,
            StringKind::AcousticGuitar | StringKind::NylonGuitar | StringKind::ElectricGuitar
        );
        StringParams {
            kind,
            pluck_position: kind.traits().pluck,
            damping: if guitar { 0.28 } else { 0.5 },
            brightness: if guitar { 0.82 } else { 0.5 },
            pick_hardness: if guitar { 0.75 } else { 0.5 },
            double_course: 1.0,
            course_detune: 1.0,
            body: 1.0,
            release: 0.35,
            variation: 0.6,
            level: 1.0,
        }
    }
}

// ---------------------------------------------------------------------------
// One waveguide string
// ---------------------------------------------------------------------------

struct WgString {
    line: DelayLine,
    lp: OnePole,
    /// Fractional loop delay, already compensated for the loop filter's phase.
    delay: f32,
    /// Per-round-trip gain. Always < 1, which is what makes the loop stable.
    gain: f32,
    pickup_frac: f32,
    pickup_tap: f32,
    pickup_depth: f32,
    buzz: f32,
    buzz_env: f32,
    buzz_decay: f32,
}

impl WgString {
    fn new(max_len: usize) -> Self {
        WgString {
            line: DelayLine::new(max_len),
            lp: OnePole::default(),
            delay: 64.0,
            gain: 0.0,
            pickup_frac: 0.0,
            pickup_tap: 0.0,
            pickup_depth: 0.0,
            buzz: 0.0,
            buzz_env: 0.0,
            buzz_decay: 0.999,
        }
    }

    /// Derive the loop delay and gain for `freq` with the given loop-filter
    /// cutoff and target T60.
    fn tune(&mut self, freq: f32, cut: f32, t60: f32, sr: f32) {
        let max_d = (self.line.len() - 4) as f32;
        // Nothing non-finite may get this far. `f32::clamp` *panics* when either
        // bound is NaN, and `period` becomes a clamp bound below, so a single
        // NaN frequency would take down the audio thread rather than just
        // sounding wrong. Sanitise here as well as at the callers.
        let f = san(freq, 220.0).clamp(1.0, sr * 0.45);
        let period = (sr / f).clamp(4.0, max_d);
        let cut = san(cut, sr * 0.2).clamp(20.0, sr * 0.45);
        let t60 = san(t60, 1.0).clamp(0.02, 20.0);
        self.lp.set_cutoff(cut, sr);

        let a = (-2.0 * PI * cut / sr).exp();
        let w = 2.0 * PI * (f / sr).clamp(1.0e-5, 0.45);
        let (sw, cw) = (w.sin(), w.cos());
        // Exact phase delay of the loop filter at the fundamental. Subtracting
        // it from the period is what keeps the pitch accurate; using the DC
        // group delay (or ignoring it) flattens every note.
        let pd = (a * sw).atan2(1.0 - a * cw) / w;
        self.delay = (period - pd).clamp(2.0, period);

        // Loop-filter magnitude at the fundamental. Dividing it out means the
        // requested T60 actually holds for the fundamental instead of being
        // swamped by filter loss, while everything above f0 still decays faster.
        let hm = ((1.0 - a) / (1.0 - a * cw).hypot(a * sw).max(1.0e-9)).clamp(0.05, 1.0);
        // g^(freq * t60) = 10^-3.
        let g = (-6.9078 / (t60.max(0.02) * f)).exp();
        // The filter's maximum magnitude is at DC, where it is 1, so clamping
        // the raw gain below 1 bounds the loop gain at every frequency.
        self.gain = (g / hm).clamp(0.0, 0.9995);

        self.pickup_tap = if self.pickup_frac > 0.0 && self.delay > 8.0 {
            (self.pickup_frac * period).clamp(1.0, self.delay - 2.0)
        } else {
            0.0
        };
        self.buzz_decay = (-1.0 / (0.25 * sr)).exp();
    }

    /// Load one period of the excitation and clear all filter state.
    fn pluck(&mut self, shape: &[f32], m: usize, amp: f32) {
        self.line.clear();
        self.lp.reset();
        self.buzz_env = 0.0;
        // Two extra samples of wrap-around so the reader never lands on a slot
        // that was never written.
        for i in 0..m + 2 {
            self.line.write(shape[i % m] * amp);
        }
    }

    fn silence(&mut self) {
        self.line.clear();
        self.lp.reset();
        self.buzz_env = 0.0;
    }

    #[inline]
    fn tick(&mut self) -> f32 {
        let y = self.line.read(self.delay);
        let mut v = self.lp.process(y) * self.gain;

        if self.buzz > 0.0 {
            let a = v.abs();
            self.buzz_env = if a > self.buzz_env {
                a
            } else {
                self.buzz_env * self.buzz_decay
            };
            // The jawari is a curved bridge the string slaps against on one side
            // only, so the nonlinearity is asymmetric — that asymmetry is the
            // buzz. Tracking the threshold to the envelope keeps it audible for
            // the whole note. |f(v)| <= |v|, so the loop stays contracting.
            let t = self.buzz_env * 0.5;
            if v > t {
                v = t + (v - t) * (1.0 - self.buzz);
            }
        }

        self.line.write(v);

        if self.pickup_tap > 0.0 {
            // A magnetic pickup senses one point on the string, which combs the
            // output: nulls on every (1/pickup)-th harmonic.
            y - self.pickup_depth * self.line.read((self.delay - self.pickup_tap).max(1.0))
        } else {
            y
        }
    }
}

// ---------------------------------------------------------------------------
// Voice
// ---------------------------------------------------------------------------

/// One plucked-string voice: two waveguide strings (for double courses), an
/// optional sympathetic-resonance bank, and a fixed body filter.
pub struct StringVoice {
    sample_rate: f32,
    a: WgString,
    b: WgString,
    /// One prebuilt body filter per kind, so switching instruments never
    /// allocates on the audio thread.
    bodies: Vec<BodyFilter>,
    symp: [Mode; SYMP_FREQS.len()],
    symp_drive: [f32; SYMP_FREQS.len()],
    symp_mix: f32,
    scratch: Vec<f32>,
    dc: OnePole,

    kind: StringKind,
    body_index: usize,
    amp_a: f32,
    amp_b: f32,
    out_gain: f32,

    attack: f32,
    attack_coef: f32,
    env: f32,
    env_decay: f32,
    rel_gain: f32,
    rel_coef: f32,
    releasing: bool,
    active: bool,
    age: u32,

    // Latched note state, needed to re-tune when a param changes mid-note.
    note_freq: f32,
    freq_a: f32,
    freq_b: f32,
    jit_decay: f32,
    jit_bright: f32,
    cached_damping: f32,
    cached_brightness: f32,
    cached_releasing: bool,
    /// Pitch multiplier from the wheel. 1.0 is unbent.
    ///
    /// ⚠ **Applied inside `retune` rather than written into `freq_a`/`freq_b`**,
    /// so the struck pitch stays the struck pitch and a bend is always relative
    /// to it. Writing it into the latched frequencies would compound: every
    /// wheel move would bend the already-bent string again.
    bend: f32,
    cached_bend: f32,
}

impl StringVoice {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.clamp(8000.0, 384000.0);
        let max_len = (sr / MIN_FREQ) as usize + 8;
        let mut v = StringVoice {
            sample_rate: sr,
            a: WgString::new(max_len),
            b: WgString::new(max_len),
            bodies: Vec::new(),
            symp: [Mode::default(); SYMP_FREQS.len()],
            symp_drive: [0.0; SYMP_FREQS.len()],
            symp_mix: 0.0,
            scratch: vec![0.0; max_len],
            dc: OnePole::default(),
            kind: StringKind::AcousticGuitar,
            body_index: 0,
            amp_a: 1.0,
            amp_b: 0.0,
            out_gain: 0.0,
            attack: 1.0,
            attack_coef: 1.0,
            env: 0.0,
            env_decay: 0.999,
            rel_gain: 1.0,
            rel_coef: 0.999,
            releasing: false,
            active: false,
            age: 0,
            note_freq: 220.0,
            freq_a: 220.0,
            freq_b: 220.0,
            jit_decay: 1.0,
            jit_bright: 1.0,
            cached_damping: 0.5,
            cached_brightness: 0.5,
            cached_releasing: false,
            bend: 1.0,
            cached_bend: 1.0,
        };
        v.build_rate_dependent();
        v
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.clamp(8000.0, 384000.0);
        if (sr - self.sample_rate).abs() < 0.5 && !self.bodies.is_empty() {
            return;
        }
        self.sample_rate = sr;
        let max_len = (sr / MIN_FREQ) as usize + 8;
        self.a = WgString::new(max_len);
        self.b = WgString::new(max_len);
        self.scratch = vec![0.0; max_len];
        self.build_rate_dependent();
        self.reset();
    }

    /// Everything that depends only on the sample rate. Allocates, so it may
    /// only be called from `new` / `set_sample_rate`.
    fn build_rate_dependent(&mut self) {
        let sr = self.sample_rate;
        self.bodies = TRAITS.iter().map(|t| BodyFilter::new(t.body, sr)).collect();
        self.dc.set_cutoff(15.0, sr);
        self.env_decay = (-1.0 / (0.05 * sr)).exp();
        for (i, &f) in SYMP_FREQS.iter().enumerate() {
            self.symp[i].set(f, SYMP_T60, sr);
            // Normalise the drive so each mode's peak gain is ~1: the resonance
            // gain of a two-pole is about 1 / (2 (1-r) sin w).
            let r = (-6.9078 / (SYMP_T60 * sr)).exp();
            let w = 2.0 * PI * f / sr;
            self.symp_drive[i] = 2.0 * (1.0 - r) * w.sin().max(1.0e-6);
        }
    }

    pub fn note_on(&mut self, freq_hz: f32, velocity: f32, p: &StringParams, rng: &mut Rng) {
        let sr = self.sample_rate;
        let vel = san(velocity, 0.8).clamp(0.05, 1.0);
        let var = san(p.variation, 0.0).clamp(0.0, 1.0);
        let tr = p.kind.traits();

        self.kind = p.kind;
        self.body_index = p.kind.index();
        self.cached_damping = san(p.damping, 0.5);
        self.cached_brightness = san(p.brightness, 0.5);
        self.cached_releasing = false;

        // Per-note variation. Without this, repeated notes are identical and the
        // ear immediately hears a sampler.
        self.jit_decay = 1.0 + var * rng.bipolar() * 0.12;
        self.jit_bright = 1.0 + var * rng.bipolar() * 0.10;
        let pos_jit = var * rng.bipolar() * 0.035;
        let cents_jit = var * rng.bipolar() * 2.5;

        let max_f = (sr / 8.0).min(MAX_FREQ);
        let f = san(freq_hz, 220.0).clamp(MIN_FREQ, max_f.max(MIN_FREQ + 1.0));
        self.note_freq = f;
        self.freq_a = (f * cents_to_ratio(cents_jit)).clamp(MIN_FREQ, max_f);

        let course = if tr.course_cents > 0.0 {
            san(p.double_course, 1.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cents_b = tr.course_cents * san(p.course_detune, 1.0).clamp(0.0, 4.0);
        self.freq_b =
            (f * cents_to_ratio(-cents_b + var * rng.bipolar() * 1.5)).clamp(MIN_FREQ, max_f);

        self.adopt_kind();

        self.releasing = false;
        self.rel_gain = 1.0;
        self.rel_coef = (-6.9078 / (san(p.release, 0.35).clamp(0.02, 4.0) * sr)).exp();
        // ⚠ **Struck unbent.** `Voice::render` re-applies the live wheel on the
        // first sample, so the bend is expressed in one place.
        self.bend = 1.0;
        self.cached_bend = 1.0;
        self.retune(p);

        // Excitation. Harder playing narrows the pick contact area (brighter),
        // adds scrape noise, and drifts slightly toward the bridge.
        let hard = san(p.pick_hardness, 0.5).clamp(0.0, 1.0);
        let vel_bright = 0.35 + 1.3 * vel;
        let pick_cut = (tr.pick_ratio * (0.5 + hard) * vel_bright * f).clamp(f * 1.2, sr * 0.45);
        let smooth = (-2.0 * PI * pick_cut / sr).exp();
        let noise = tr.noise * (0.4 + 0.6 * vel);
        let pos = (san(p.pluck_position, tr.pluck) + pos_jit) * (1.0 - 0.15 * vel);
        let pos = pos.clamp(0.02, 0.98);
        let amp = 0.45 * vel.powf(0.8);

        let ma = (self.a.delay.round().max(4.0) as usize).min(self.scratch.len());
        build_pluck(&mut self.scratch, ma, pos, smooth, noise, rng);
        self.a.pluck(&self.scratch, ma, amp);

        if course > 0.0 {
            // The two strings of a course are never struck identically.
            let pos_b = (pos * (1.0 + var * rng.bipolar() * 0.15)).clamp(0.02, 0.98);
            let mb = (self.b.delay.round().max(4.0) as usize).min(self.scratch.len());
            build_pluck(&mut self.scratch, mb, pos_b, smooth, noise, rng);
            self.b
                .pluck(&self.scratch, mb, amp * (0.85 + 0.15 * rng.next_f32()));
            let w = 0.85 * course;
            self.amp_a = 1.0 / (1.0 + w);
            self.amp_b = w / (1.0 + w);
        } else {
            self.b.silence();
            self.amp_a = 1.0;
            self.amp_b = 0.0;
        }

        for m in &mut self.symp {
            m.reset();
        }
        self.dc.reset();
        // Every body, not just this note's: a biquad that is not being processed
        // holds its state frozen forever, so a filter left charged by an earlier
        // note of a different kind would fire that energy off as a click the
        // moment `kind` was automated back to it mid-note.
        for b in &mut self.bodies {
            b.reset();
        }

        self.out_gain = tr.level;
        self.attack = 0.0;
        self.attack_coef = 1.0 - (-1.0 / (tr.attack_ms.max(0.2) * 0.001 * sr)).exp();
        self.env = 0.0;
        self.age = 0;
        self.active = true;
    }

    pub fn note_off(&mut self) {
        if self.active && !self.releasing {
            self.releasing = true;
            self.rel_gain = 1.0;
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn reset(&mut self) {
        self.a.silence();
        self.b.silence();
        for m in &mut self.symp {
            m.reset();
        }
        for b in &mut self.bodies {
            b.reset();
        }
        self.dc.reset();
        self.env = 0.0;
        self.attack = 0.0;
        self.rel_gain = 1.0;
        self.releasing = false;
        self.cached_releasing = false;
        self.active = false;
        self.age = 0;
    }

    /// Per-string state that belongs to the *kind* rather than to the note.
    ///
    /// `kind` is a live parameter, so this has to run again whenever it changes
    /// mid-note; otherwise a sitar's buzzing bridge and sympathetic strings
    /// follow you onto a bass guitar, and an electric guitar you switched *to*
    /// never gets its pickup comb.
    fn adopt_kind(&mut self) {
        let tr = self.kind.traits();
        self.a.pickup_frac = tr.pickup;
        self.a.pickup_depth = tr.pickup_depth;
        self.a.buzz = tr.buzz;
        self.b.pickup_frac = tr.pickup;
        self.b.pickup_depth = tr.pickup_depth;
        self.b.buzz = tr.buzz;
        self.symp_mix = tr.sympathetic;
    }

    /// Recompute loop coefficients from the current params and latched note.
    fn retune(&mut self, p: &StringParams) {
        let tr = self.kind.traits();
        let sr = self.sample_rate;

        // 0.5 is natural; 0 quadruples the decay, 1 quarters it.
        let damp_mul = (4.0f32).powf(1.0 - 2.0 * self.cached_damping.clamp(0.0, 1.0));
        // Real strings lose energy faster the higher they are pitched — radiation
        // and internal damping both rise with frequency. The 0.4 exponent is a
        // decent fit to measured guitar decay-vs-pitch curves.
        let pitch_mul = (220.0 / self.note_freq.max(1.0)).powf(0.4).clamp(0.25, 3.0);
        let mut t60 = (tr.decay * damp_mul * pitch_mul * self.jit_decay).clamp(0.02, 20.0);

        let bright_mul = (4.0f32).powf(2.0 * self.cached_brightness.clamp(0.0, 1.0) - 1.0);
        let mut cut_scale = 1.0;
        if self.releasing {
            // A hand on the strings is both faster and duller. The output fade
            // (`rel_coef`, T60 = release) runs on top of this, so the string is
            // damped over twice the requested release and the two together land
            // back near it.
            t60 = t60.min(san(p.release, 0.35).clamp(0.02, 4.0) * 2.0);
            cut_scale = 0.35;
        }
        let base = tr.bright_hz * bright_mul * self.jit_bright * cut_scale;

        // ⚠ **The bend moves the string, not the model of the string.**
        // `note_freq` above still drives the decay-vs-pitch curve from the
        // *fretted* note, which is what a real bend does: pulling a string
        // sideways raises its pitch without turning it into a shorter string.
        let bend = if self.bend.is_finite() && self.bend > 0.0 {
            self.bend
        } else {
            1.0
        };
        let f_a = self.freq_a * bend;
        let f_b = self.freq_b * bend;
        let cut_a = base.max(f_a * tr.bright_ratio);
        let cut_b = base.max(f_b * tr.bright_ratio);
        self.a.tune(f_a, cut_a, t60, sr);
        self.b.tune(f_b, cut_b, t60, sr);
    }

    /// Bend the string to `ratio` x its plucked pitch.
    ///
    /// ⚠ **Stored, not acted on.** `retune` needs the params and `set_bend` has
    /// none, so the next `render` picks it up through the change gate it
    /// already runs — one retune path rather than two.
    pub fn set_bend(&mut self, ratio: f32) {
        if ratio.is_finite() && ratio > 0.0 {
            self.bend = ratio;
        }
    }

    pub fn render(&mut self, p: &StringParams) -> f32 {
        if !self.active {
            return 0.0;
        }
        // Sanitised before comparison: a NaN param compares unequal to itself,
        // which would otherwise force a full retune (two `exp`/`atan2`/`hypot`
        // sets) on every single sample.
        let damping = san(p.damping, 0.5);
        let brightness = san(p.brightness, 0.5);
        if p.kind != self.kind
            || damping != self.cached_damping
            || brightness != self.cached_brightness
            || self.releasing != self.cached_releasing
            // ⚠ **Through the retune gate that already exists**, rather than a
            // second one. A waveguide bends by changing its delay length, which
            // is what `retune` does — so a bent string is a re-tuned string and
            // there is nothing else to build.
            || self.bend != self.cached_bend
        {
            if p.kind != self.kind {
                self.kind = p.kind;
                self.body_index = p.kind.index();
                self.out_gain = p.kind.traits().level;
                self.adopt_kind();
            }
            self.cached_damping = damping;
            self.cached_brightness = brightness;
            // `note_off` has no access to the params, so the hand-damping retune
            // has to be picked up here on the first sample after the transition.
            // Without this the whole `releasing` branch of `retune` is dead code
            // and a released note keeps its full sustain and brightness while an
            // output fade takes it away.
            self.cached_releasing = self.releasing;
            self.cached_bend = self.bend;
            self.retune(p);
        }

        let mut s = self.a.tick() * self.amp_a;
        if self.amp_b > 0.0 {
            s += self.b.tick() * self.amp_b;
        }

        if self.symp_mix > 0.0 {
            // Sympathetic strings are excited by the played string through the
            // bridge. Fixed pitches, feed-forward only, so they cannot
            // destabilise the waveguide.
            let mut sy = 0.0;
            for (m, &d) in self.symp.iter_mut().zip(self.symp_drive.iter()) {
                sy += m.process_driven(s * d);
            }
            s += (sy * (1.0 / SYMP_FREQS.len() as f32) * self.symp_mix).clamp(-4.0, 4.0);
        }

        // The pluck shape and the asymmetric bridge both leave DC behind.
        s -= self.dc.process(s);

        let tr = self.kind.traits();
        let mix = (san(p.body, 1.0).clamp(0.0, 1.0) * tr.body_mix).clamp(0.0, 1.0);
        let out = if mix > 0.0 {
            let wet = self.bodies[self.body_index].process(s);
            s * (1.0 - mix) + wet * mix
        } else {
            s
        };

        self.attack += (1.0 - self.attack) * self.attack_coef;
        if self.releasing {
            self.rel_gain *= self.rel_coef;
        }
        let mut y =
            out * self.out_gain * self.attack * self.rel_gain * san(p.level, 1.0).clamp(0.0, 4.0);

        if !y.is_finite() {
            self.reset();
            return 0.0;
        }
        y = soft_clip(y);

        let a = y.abs();
        self.env = if a > self.env {
            a
        } else {
            self.env * self.env_decay
        };
        self.age = self.age.saturating_add(1);
        if self.age > 256 && (self.env < 1.5e-4 || (self.releasing && self.rel_gain < 1.0e-4)) {
            self.active = false;
        }
        y
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Build one period of the initial velocity wave of a plucked string.
///
/// A string pulled aside at `pos` starts as a triangle peaking there; its
/// transverse velocity wave is that triangle's derivative, i.e. a rectangle with
/// duty cycle `pos` and zero mean. Its harmonic amplitudes are `sin(n*pi*pos)/n`
/// — the 1/n rolloff of a real pluck, with a null on every (1/pos)-th harmonic.
fn build_pluck(buf: &mut [f32], m: usize, pos: f32, smooth: f32, noise: f32, rng: &mut Rng) {
    if m < 4 || buf.len() < m {
        return;
    }
    let k = ((pos * m as f32).round() as usize).clamp(1, m - 1);
    let (hi, lo) = (1.0 - pos, -pos);
    for (i, x) in buf[..m].iter_mut().enumerate() {
        *x = if i < k { hi } else { lo } + noise * rng.bipolar();
    }

    // Circular one-pole smoothing: the finite width of the pick or fingertip.
    // Two warm-up passes let the filter state converge so the result is truly
    // periodic and does not glitch where the buffer wraps.
    let a = smooth.clamp(0.0, 0.9999);
    let mut z = 0.0;
    for _ in 0..2 {
        for &x in buf[..m].iter() {
            z = x * (1.0 - a) + z * a;
        }
    }
    for x in buf[..m].iter_mut() {
        z = *x * (1.0 - a) + z * a;
        *x = z;
    }

    let mean = buf[..m].iter().sum::<f32>() / m as f32;
    let mut peak = 0.0f32;
    for x in buf[..m].iter_mut() {
        *x -= mean;
        peak = peak.max(x.abs());
    }
    let g = if peak > 1.0e-9 { 1.0 / peak } else { 0.0 };
    for x in buf[..m].iter_mut() {
        *x *= g;
    }
}

/// Replace a non-finite value with a safe default.
///
/// Two reasons this exists rather than trusting the caller. `f32::clamp` panics
/// outright if either bound is NaN, and several bounds here are derived from
/// params (`period`, `f * 1.2`), so one NaN automation value would panic the
/// audio thread. And a NaN that reaches the delay line poisons the feedback loop
/// permanently — the voice would be silently killed by the finiteness guard in
/// `render` even after the param recovered.
#[inline]
fn san(x: f32, fallback: f32) -> f32 {
    if x.is_finite() {
        x
    } else {
        fallback
    }
}

/// Cubic soft clip: unity gain for small signals, hard-bounded to +/-1.0.
/// Monotonic on the whole active range, so it never folds back.
#[inline]
fn soft_clip(x: f32) -> f32 {
    if x >= 1.5 {
        1.0
    } else if x <= -1.5 {
        -1.0
    } else {
        x - x * x * x / 6.75
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::dominant_bin;

    fn render_note(
        kind: StringKind,
        freq: f32,
        sr: f32,
        secs: f32,
        seed: u64,
    ) -> (Vec<f32>, StringVoice, StringParams) {
        let p = StringParams::for_kind(kind);
        let mut v = StringVoice::new(sr);
        let mut rng = Rng::new(seed);
        v.note_on(freq, 0.85, &p, &mut rng);
        let n = (sr * secs) as usize;
        let mut buf = Vec::with_capacity(n);
        for _ in 0..n {
            buf.push(v.render(&p));
        }
        (buf, v, p)
    }

    fn check_finite(buf: &[f32], what: &str) -> f32 {
        let mut peak = 0.0f32;
        for (i, &x) in buf.iter().enumerate() {
            assert!(x.is_finite(), "{what}: non-finite sample at {i}");
            peak = peak.max(x.abs());
        }
        assert!(peak <= 1.5, "{what}: peak {peak} out of range");
        peak
    }

    /// Params arrive from automation and modulation, so a NaN or an infinity in
    /// any of them is a matter of when, not if. None of them may panic (several
    /// `f32::clamp` bounds here are derived from params, and `clamp` panics on a
    /// NaN bound), and none may permanently poison the feedback loop.
    #[test]
    fn hostile_params_never_panic() {
        let sr = 48000.0;
        let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, 0.0, 1e30];
        for &b in bad.iter() {
            for slot in 0..12 {
                let mut p = StringParams::for_kind(StringKind::Sitar);
                match slot {
                    0 => p.pluck_position = b,
                    1 => p.damping = b,
                    2 => p.brightness = b,
                    3 => p.pick_hardness = b,
                    4 => p.double_course = b,
                    5 => p.course_detune = b,
                    6 => p.body = b,
                    7 => p.release = b,
                    8 => p.variation = b,
                    9 => p.level = b,
                    _ => {}
                }
                let (f, vel) = match slot {
                    10 => (b, 0.8),
                    11 => (220.0, b),
                    _ => (220.0, 0.8),
                };
                let mut v = StringVoice::new(sr);
                let mut rng = Rng::new(1);
                v.note_on(f, vel, &p, &mut rng);
                for i in 0..2000 {
                    let y = v.render(&p);
                    assert!(y.is_finite(), "slot {slot} = {b}: sample {i} is {y}");
                    assert!(y.abs() <= 1.0, "slot {slot} = {b}: sample {i} is {y}");
                }
                v.note_off();
                for _ in 0..2000 {
                    v.render(&p);
                }
            }
        }
    }

    /// The loop is contracting by construction; this is the empirical backstop.
    /// Nothing may be louder nine seconds in than it was one second in.
    #[test]
    fn nothing_self_oscillates() {
        for &sr in &[44100.0f32, 192000.0] {
            for &f in &[20.5f32, 1760.0] {
                for &kind in StringKind::ALL {
                    let mut p = StringParams::for_kind(kind);
                    p.damping = 0.0;
                    p.brightness = 1.0;
                    p.pick_hardness = 1.0;
                    let mut v = StringVoice::new(sr);
                    let mut rng = Rng::new(5);
                    v.note_on(f, 1.0, &p, &mut rng);
                    // Skip the attack and the body's ring-up, which legitimately
                    // rise; then compare two windows far enough apart that decay
                    // dominates double-course beating.
                    let sec = sr as usize;
                    for _ in 0..sec / 2 {
                        v.render(&p);
                    }
                    let mut early = 0.0f32;
                    for _ in 0..sec {
                        early = early.max(v.render(&p).abs());
                    }
                    for _ in 0..sec * 6 {
                        v.render(&p);
                    }
                    let mut late = 0.0f32;
                    for _ in 0..sec {
                        late = late.max(v.render(&p).abs());
                    }
                    assert!(
                        late < early || early == 0.0,
                        "{} @ {f} Hz {sr}: late peak {late} >= early peak {early}",
                        kind.name()
                    );
                }
            }
        }
    }

    /// A held note must still free its voice eventually, even with damping at
    /// its longest setting. Otherwise the polyphony allocator starves.
    #[test]
    fn held_notes_free_their_voice() {
        let sr = 48000.0;
        for &kind in StringKind::ALL {
            for &f in &[20.5f32, 220.0] {
                let mut p = StringParams::for_kind(kind);
                p.damping = 0.0;
                let mut v = StringVoice::new(sr);
                let mut rng = Rng::new(6);
                v.note_on(f, 1.0, &p, &mut rng);
                let mut n = 0usize;
                // The T60 ceiling in `retune` is 20 s; allow the -76 dB tail.
                let cap = (sr * 30.0) as usize;
                while v.is_active() && n < cap {
                    v.render(&p);
                    n += 1;
                }
                assert!(
                    n < cap,
                    "{} @ {f} Hz never freed the voice while held",
                    kind.name()
                );
            }
        }
    }

    /// `note_off` must damp the *string*, not merely fade the output. The
    /// `releasing` branch of `retune` is only reachable from `render`, so this
    /// is what stops it silently becoming dead code again.
    #[test]
    fn note_off_damps_the_string_itself() {
        let sr = 48000.0;
        for &kind in StringKind::ALL {
            let mut p = StringParams::for_kind(kind);
            // Shorter than every kind's natural decay, so the damping must bite
            // for all of them. (With a release *longer* than the natural decay
            // the gain correctly stays put and only the cutoff drops.)
            p.release = 0.05;
            let mut v = StringVoice::new(sr);
            let mut rng = Rng::new(2);
            v.note_on(220.0, 1.0, &p, &mut rng);
            for _ in 0..4800 {
                v.render(&p);
            }
            let before = v.a.gain;
            v.note_off();
            v.render(&p);
            assert!(
                v.a.gain < before * 0.99,
                "{}: loop gain barely moved on note_off ({before} -> {})",
                kind.name(),
                v.a.gain
            );
        }
    }

    /// The retune at note-off shifts the loop delay by a fraction of a sample.
    /// That must not put a step in the output.
    #[test]
    fn note_off_does_not_click() {
        let sr = 48000.0;
        for &kind in StringKind::ALL {
            let p = StringParams::for_kind(kind);
            let mut v = StringVoice::new(sr);
            let mut rng = Rng::new(17);
            v.note_on(220.0, 1.0, &p, &mut rng);
            let (mut prev, mut normal) = (0.0f32, 0.0f32);
            for _ in 0..9600 {
                let y = v.render(&p);
                normal = normal.max((y - prev).abs());
                prev = y;
            }
            v.note_off();
            let mut jump = 0.0f32;
            for _ in 0..64 {
                let y = v.render(&p);
                jump = jump.max((y - prev).abs());
                prev = y;
            }
            assert!(
                jump <= normal * 1.5 + 1e-4,
                "{}: note_off step {jump} against a normal max slew of {normal}",
                kind.name()
            );
        }
    }

    /// `kind` is a live parameter, so the per-string state it owns has to follow
    /// it. Otherwise a sitar's buzzing bridge and sympathetic strings keep
    /// playing after you have automated the voice onto a bass.
    #[test]
    fn kind_switch_carries_no_stale_state() {
        let sr = 48000.0;
        let mut v = StringVoice::new(sr);
        let mut rng = Rng::new(8);
        let mut p = StringParams::for_kind(StringKind::Sitar);
        v.note_on(220.0, 1.0, &p, &mut rng);
        for (i, &kind) in StringKind::ALL.iter().cycle().take(39).enumerate() {
            p.kind = kind;
            p.damping = (i as f32 * 0.13) % 1.0;
            p.brightness = (i as f32 * 0.29) % 1.0;
            for _ in 0..800 {
                let y = v.render(&p);
                assert!(y.is_finite() && y.abs() <= 1.0, "{}: {y}", kind.name());
            }
            let tr = kind.traits();
            assert_eq!(v.a.buzz, tr.buzz, "stale buzz on {}", kind.name());
            assert_eq!(
                v.a.pickup_frac,
                tr.pickup,
                "stale pickup on {}",
                kind.name()
            );
            assert_eq!(
                v.symp_mix,
                tr.sympathetic,
                "stale sympathetics on {}",
                kind.name()
            );
        }
    }

    /// The pluck shape and the sitar's one-sided bridge both leave DC behind,
    /// and the loop gain sits close enough to 1 to integrate it. It must not
    /// survive into the output.
    #[test]
    fn output_carries_no_dc() {
        let sr = 48000.0;
        for &kind in StringKind::ALL {
            let (buf, _, _) = render_note(kind, 146.83, sr, 3.0, 4);
            let tail = &buf[buf.len() / 2..];
            let mean = tail.iter().sum::<f32>() / tail.len() as f32;
            let rms = (tail.iter().map(|x| x * x).sum::<f32>() / tail.len() as f32).sqrt();
            assert!(
                mean.abs() < 0.02 && mean.abs() <= rms.max(1e-6) * 0.5,
                "{}: DC offset {mean} against rms {rms}",
                kind.name()
            );
        }
    }

    /// The delay has to be genuinely fractional. Truncating it to whole samples
    /// costs 1/period of the pitch — inaudible at 82 Hz and nearly a semitone at
    /// 1.3 kHz — so this measures cents, not bins.
    #[test]
    fn pitch_is_accurate_to_a_few_cents() {
        let sr = 48000.0;
        for &kind in StringKind::ALL {
            for &f in &[82.41f32, 220.0, 440.0, 1318.5] {
                let mut buf = analysis_buffer(kind, f, 0.5, 0.05, sr);
                // Hann first: parabolic peak interpolation carries ~0.15 bin of
                // bias on a rectangular window, which is 9 cents down at 82 Hz.
                for (i, x) in buf.iter_mut().enumerate() {
                    *x *= 0.5 - 0.5 * (2.0 * PI * i as f32 / (FFT_N as f32 - 1.0)).cos();
                }
                let mag = crate::fft::magnitude_spectrum(&buf);
                let k0 = (f * FFT_N as f32 / sr).round() as usize;
                let lo = k0 - 3;
                let kb = lo
                    + mag[lo..k0 + 4]
                        .iter()
                        .enumerate()
                        .max_by(|a, b| a.1.total_cmp(b.1))
                        .map(|(i, _)| i)
                        .unwrap_or(3);
                let (a, b, c) = (mag[kb - 1], mag[kb], mag[kb + 1]);
                let d = a - 2.0 * b + c;
                let off = if d.abs() > 1e-12 {
                    0.5 * (a - c) / d
                } else {
                    0.0
                };
                let est = (kb as f32 + off) * sr / FFT_N as f32;
                let cents = 1200.0 * (est / f).log2();
                // The double-course kinds are deliberately a few cents flat: the
                // second string of the pair is detuned downward.
                let tol = if kind.traits().course_cents > 0.0 {
                    6.0
                } else {
                    3.0
                };
                assert!(
                    cents.abs() < tol,
                    "{} at {f} Hz: measured {est} Hz, {cents} cents off",
                    kind.name()
                );
            }
        }
    }

    /// The per-kind `level` trims exist so that switching instruments does not
    /// jump the output level. Guards against a body-gain edit silently blowing
    /// one kind out of proportion.
    #[test]
    fn kinds_are_level_matched() {
        let sr = 48000.0;
        for &kind in StringKind::ALL {
            let mut pk = 0.0f32;
            for &f in &[55.0f32, 110.0, 220.0, 440.0, 880.0] {
                let (buf, _, _) = render_note(kind, f, sr, 1.0, 1);
                pk = pk.max(crate::peak(&buf));
            }
            assert!(
                (0.22..=0.46).contains(&pk),
                "{} peaks at {pk}, out of step with the other kinds",
                kind.name()
            );
        }
    }

    #[test]
    fn kind_table_is_consistent() {
        assert_eq!(StringKind::ALL.len(), TRAITS.len());
        for (i, k) in StringKind::ALL.iter().enumerate() {
            assert_eq!(k.index(), i, "index mismatch for {}", k.name());
            assert!(!k.name().is_empty());
        }
    }

    #[test]
    fn every_kind_is_audible_at_every_pitch() {
        let sr = 48000.0;
        for (ki, &kind) in StringKind::ALL.iter().enumerate() {
            for (fi, &f) in [55.0f32, 110.0, 220.0, 440.0, 880.0].iter().enumerate() {
                let (buf, _, _) = render_note(kind, f, sr, 0.5, (ki * 17 + fi) as u64 + 1);
                let peak = check_finite(&buf, kind.name());
                assert!(
                    peak > 0.02,
                    "{} at {f} Hz is near-silent (peak {peak})",
                    kind.name()
                );
            }
        }
    }

    #[test]
    fn bounded_at_rate_and_pitch_extremes() {
        for &sr in &[44100.0f32, 96000.0, 192000.0] {
            for &f in &[20.5f32, 4000.0] {
                for (ki, &kind) in StringKind::ALL.iter().enumerate() {
                    let mut p = StringParams::for_kind(kind);
                    // Push every control to its most excitable setting.
                    p.damping = 0.0;
                    p.brightness = 1.0;
                    p.pick_hardness = 1.0;
                    p.level = 1.0;
                    let mut v = StringVoice::new(sr);
                    let mut rng = Rng::new(ki as u64 + 7);
                    v.note_on(f, 1.0, &p, &mut rng);
                    let n = (sr * 0.25) as usize;
                    let mut buf = Vec::with_capacity(n);
                    for _ in 0..n {
                        buf.push(v.render(&p));
                    }
                    check_finite(&buf, kind.name());
                }
            }
        }
    }

    #[test]
    fn note_on_clears_a_stolen_voice() {
        let sr = 48000.0;
        let p = StringParams::for_kind(StringKind::Harp);
        let mut v = StringVoice::new(sr);
        let mut rng = Rng::new(3);
        v.note_on(110.0, 1.0, &p, &mut rng);
        for _ in 0..2400 {
            v.render(&p);
        }
        // Steal the voice with a near-silent pluck: whatever comes out must be
        // small, i.e. none of the old note's energy survived.
        v.note_on(110.0, 0.05, &p, &mut rng);
        let mut peak = 0.0f32;
        for _ in 0..4800 {
            peak = peak.max(v.render(&p).abs());
        }
        assert!(peak < 0.12, "stolen voice carried over ringing: {peak}");
    }

    #[test]
    fn goes_inactive_after_note_off() {
        let sr = 48000.0;
        for &kind in StringKind::ALL {
            let p = StringParams::for_kind(kind);
            let mut v = StringVoice::new(sr);
            let mut rng = Rng::new(11);
            v.note_on(220.0, 1.0, &p, &mut rng);
            for _ in 0..(sr * 0.1) as usize {
                v.render(&p);
            }
            assert!(v.is_active(), "{} died before note_off", kind.name());
            v.note_off();
            let mut n = 0usize;
            let limit = (sr * 2.0) as usize;
            while v.is_active() && n < limit {
                v.render(&p);
                n += 1;
            }
            assert!(
                !v.is_active(),
                "{} still active 2 s after note_off",
                kind.name()
            );
        }
    }

    #[test]
    fn idle_voice_is_silent_and_inactive() {
        let p = StringParams::default();
        let mut v = StringVoice::new(48000.0);
        assert!(!v.is_active());
        for _ in 0..1000 {
            assert_eq!(v.render(&p), 0.0);
        }
    }

    const FFT_N: usize = 16384;

    /// Render the sounding portion of a note for spectral analysis. `skip` must
    /// stay short enough that short-decay kinds (palm mute) are still ringing.
    fn analysis_buffer(kind: StringKind, f: f32, pos: f32, skip: f32, sr: f32) -> Vec<f32> {
        let mut p = StringParams::for_kind(kind);
        p.pluck_position = pos;
        // The body filter and the pickup comb deliberately re-weight the
        // partials; mute both so the test measures the string itself.
        p.body = 0.0;
        p.variation = 0.0;
        let mut v = StringVoice::new(sr);
        let mut rng = Rng::new(5);
        v.note_on(f, 0.9, &p, &mut rng);
        for _ in 0..(sr * skip) as usize {
            v.render(&p);
        }
        (0..FFT_N).map(|_| v.render(&p)).collect()
    }

    /// Plucked at the midpoint, the odd-harmonic series dominates by 3:1, so the
    /// strongest bin must be the fundamental itself.
    #[test]
    fn fundamental_lands_on_the_requested_pitch() {
        let sr = 48000.0;
        for &kind in StringKind::ALL {
            for &f in &[110.0f32, 220.0, 440.0] {
                let buf = analysis_buffer(kind, f, 0.5, 0.02, sr);
                let want = f * FFT_N as f32 / sr;
                let got = dominant_bin(&buf) as f32;
                assert!(
                    (got - want).abs() <= 2.0,
                    "{} at {f} Hz: dominant bin {got}, expected {want}",
                    kind.name()
                );
            }
        }
    }

    /// At the instrument's own pluck position a higher partial may legitimately
    /// be the loudest, so the pitch claim is that every strong partial sits on a
    /// harmonic of f0 and that the fundamental is genuinely present.
    #[test]
    fn partials_are_locked_to_the_fundamental() {
        let sr = 48000.0;
        for &kind in StringKind::ALL {
            for &f in &[110.0f32, 220.0, 440.0] {
                let pos = kind.traits().pluck;
                let buf = analysis_buffer(kind, f, pos, 0.2, sr);
                let mag = crate::fft::magnitude_spectrum(&buf);
                let bin1 = f * FFT_N as f32 / sr;

                // The loudest bin must be a harmonic of f0.
                let got = dominant_bin(&buf) as f32;
                let harmonic = (got / bin1).round().max(1.0);
                assert!(
                    harmonic <= 6.0 && (got - harmonic * bin1).abs() <= 2.0,
                    "{} at {f} Hz: dominant bin {got} is not a harmonic of {bin1}",
                    kind.name()
                );

                // The fundamental must be well above the inter-partial floor.
                let k = bin1.round() as usize;
                let peak1 = mag[k - 1].max(mag[k]).max(mag[k + 1]);
                let floor = mag[k + FFT_N / 64];
                assert!(
                    peak1 > floor * 20.0,
                    "{} at {f} Hz: no fundamental ({peak1} vs floor {floor})",
                    kind.name()
                );
            }
        }
    }

    #[test]
    fn repeats_are_not_identical() {
        let sr = 48000.0;
        let p = StringParams::for_kind(StringKind::AcousticGuitar);
        let mut v = StringVoice::new(sr);
        let mut rng = Rng::new(21);
        let take = |v: &mut StringVoice, rng: &mut Rng| {
            v.note_on(220.0, 0.8, &p, rng);
            (0..4096).map(|_| v.render(&p)).collect::<Vec<f32>>()
        };
        let one = take(&mut v, &mut rng);
        let two = take(&mut v, &mut rng);
        let diff: f32 = one
            .iter()
            .zip(two.iter())
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>()
            / one.len() as f32;
        assert!(diff > 1e-3, "consecutive notes are identical (diff {diff})");
    }

    #[test]
    fn pluck_position_combs_the_spectrum() {
        // Plucking at 1/4 of the string must null the 4th harmonic relative to
        // plucking at 1/8. This is the physics the whole module rests on.
        const N: usize = 16384;
        let sr = 48000.0;
        let f = 220.0f32;
        let mut energy = [0.0f32; 2];
        for (i, &pos) in [0.25f32, 0.08].iter().enumerate() {
            let mut p = StringParams::for_kind(StringKind::AcousticGuitar);
            p.pluck_position = pos;
            p.body = 0.0;
            p.variation = 0.0;
            let mut v = StringVoice::new(sr);
            let mut rng = Rng::new(9);
            v.note_on(f, 0.9, &p, &mut rng);
            let buf: Vec<f32> = (0..N).map(|_| v.render(&p)).collect();
            let mag = crate::fft::magnitude_spectrum(&buf);
            let bin = (4.0 * f * N as f32 / sr).round() as usize;
            energy[i] = mag[bin - 1] + mag[bin] + mag[bin + 1];
        }
        assert!(
            energy[0] < energy[1] * 0.5,
            "4th harmonic not nulled by a 1/4 pluck: {:?}",
            energy
        );
    }

    #[test]
    fn sample_rate_change_is_safe() {
        let p = StringParams::for_kind(StringKind::Banjo);
        let mut v = StringVoice::new(44100.0);
        let mut rng = Rng::new(13);
        v.note_on(196.0, 1.0, &p, &mut rng);
        for _ in 0..2000 {
            v.render(&p);
        }
        v.set_sample_rate(96000.0);
        assert!(!v.is_active());
        v.note_on(196.0, 1.0, &p, &mut rng);
        let buf: Vec<f32> = (0..48000).map(|_| v.render(&p)).collect();
        let peak = check_finite(&buf, "banjo @ 96k");
        assert!(peak > 0.02, "silent after rate change: {peak}");
    }
}
