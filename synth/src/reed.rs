//! Free-reed and organ voices: tonewheel/drawbar organ, pipe organ, and the
//! metal free-reed family (accordion, bandoneon, harmonium, harmonica, melodica).
//!
//! These instruments sound wrong when built the usual synth way — a wavetable
//! through a filter — because none of them are subtractive. Each family here is
//! modelled the way the real machine actually makes sound:
//!
//! * **Tonewheel organ.** A Hammond is *additive*: nine tonewheels, each a
//!   near-pure sine, mixed by nine drawbars. The drawbar footages are not
//!   integer harmonics — they are equal-tempered scale degrees taken off the
//!   same generator, so the 5-1/3', 2-2/3', 1-3/5' and 1-1/3' bars sit slightly
//!   off the true harmonic series (the 1-3/5' is ~14 cents sharp of the 5th
//!   harmonic). That mistuning is a large part of why a Hammond shimmers.
//!   Attack comes from the *key click*: the nine bus-bar contacts close a
//!   millisecond or two apart, so each sine switches on abruptly at a random
//!   phase — a step discontinuity, not an envelope. Percussion taps the 2nd or
//!   3rd harmonic with a fast decay. A held note does not decay at all.
//! * **Pipe organ.** Ranks of flue pipes at octave/fifth footages (principal,
//!   octave, twelfth, fifteenth, mixture), each speaking at a slightly different
//!   moment, preceded by a chiff of wind noise, with the wind supply's slow
//!   unsteadiness detuning everything a few cents, inside a large stone room.
//! * **Free reeds.** A metal tongue beating through a slot chops the airflow
//!   into a sharp pulse train — a bright, buzzy, saw-like spectrum, not a
//!   filtered sine. Onset is slow because bellows pressure has to build, and
//!   the reed *flattens* under increasing pressure (the opposite of a beating
//!   reed), which gives the characteristic sag into pitch. Accordions and
//!   bandoneons carry two or three reeds per note deliberately mistuned — the
//!   "musette" beating is the signature of the instrument.
//!
//! Every kind gets fixed formant/cabinet resonances that do **not** track the
//! played pitch, and per-note randomness so repeats are not machine-gunned.
//!
//! Nothing here allocates outside `new`/`set_sample_rate`: the body resonances
//! are a fixed array of [`Biquad`]s rather than a `BodyFilter`, whose `Vec`
//! would have to be rebuilt when the kind changes at `note_on`.

use crate::resonator::{Biquad, BodyPeak, DelayLine, OnePole};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// The instruments this module covers.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReedKind {
    /// Hammond-style tonewheel organ, clean.
    DrawbarOrgan,
    /// Overdriven tonewheel organ through a hard-driven rotary cabinet.
    RockOrgan,
    /// Pipe organ: principal chorus plus mixture, in a large room.
    ChurchOrgan,
    /// Accordion with three reed banks (musette tuning).
    Accordion,
    /// Reed organ / pump organ — dark, slow, doscillateg.
    Harmonium,
    /// Diatonic harmonica: single reed, strong breath, pitch bend.
    Harmonica,
    /// Melodica: single plastic-bodied reed, thin and bright.
    Melodica,
    /// Bandoneon: darker, woodier, gently detuned twin reeds.
    Bandoneon,
}

impl ReedKind {
    pub const ALL: &'static [ReedKind] = &[
        ReedKind::DrawbarOrgan,
        ReedKind::RockOrgan,
        ReedKind::ChurchOrgan,
        ReedKind::Accordion,
        ReedKind::Harmonium,
        ReedKind::Harmonica,
        ReedKind::Melodica,
        ReedKind::Bandoneon,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            ReedKind::DrawbarOrgan => "Drawbar Organ",
            ReedKind::RockOrgan => "Rock Organ",
            ReedKind::ChurchOrgan => "Church Organ",
            ReedKind::Accordion => "Accordion",
            ReedKind::Harmonium => "Harmonium",
            ReedKind::Harmonica => "Harmonica",
            ReedKind::Melodica => "Melodica",
            ReedKind::Bandoneon => "Bandoneon",
        }
    }
}

/// Parameters for a [`ReedVoice`]. One struct serves every kind; the fields that
/// do not apply to the selected kind are simply ignored (drawbars on an
/// accordion, musette on a Hammond).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReedParams {
    pub kind: ReedKind,
    /// Output trim, 0..1.
    pub level: f32,
    /// The nine Hammond drawbars, each 0..8, in the real instrument's order:
    /// 16', 5-1/3', 8', 4', 2-2/3', 2', 1-3/5', 1-1/3', 1'.
    pub drawbars: [f32; 9],
    /// Hammond percussion tap on the attack.
    pub percussion_on: bool,
    /// Which harmonic the percussion taps: 2 (4') or 3 (2-2/3').
    pub percussion_harmonic: u8,
    /// Percussion decay in seconds (~0.2 fast, ~0.6 slow on the real thing).
    pub percussion_decay: f32,
    pub percussion_level: f32,
    /// Key-click amount, 0..1. Spreads the contact-closure times and randomises
    /// the switch-on phase of each drawbar, plus a contact-bounce noise burst.
    pub key_click: f32,
    /// Rotary (Leslie) cabinet simulation. Ignored by kinds that never had one.
    pub rotary_on: bool,
    /// Rotor speed selector: chorale (slow) or tremolo (fast).
    pub rotary_fast: bool,
    pub rotary_slow_hz: f32,
    pub rotary_fast_hz: f32,
    /// Rotary amplitude-modulation depth, 0..1 (Doppler scales with it).
    pub rotary_depth: f32,
    /// Musette / tremolo detune between reed banks, in cents.
    pub musette_detune: f32,
    /// Breath and wind noise, 0..1 (also the pipe-organ chiff amount).
    pub breath: f32,
    /// Timbre brightness, 0..1. Velocity scales this further.
    pub brightness: f32,
    /// Extra overdrive on top of the kind's own, 0..1.
    pub drive: f32,
    /// Vibrato / bellows tremolo depth, 0..1.
    pub vibrato: f32,
    /// Onset time constant in seconds.
    pub attack: f32,
    /// Release time constant in seconds.
    pub release: f32,
}

impl ReedParams {
    /// Parameters tuned for one particular instrument. `Default` is the drawbar
    /// organ; use this to get sensible starting points for the others.
    pub fn for_kind(kind: ReedKind) -> Self {
        let s = spec(kind);
        let drawbars = match kind {
            // 888 000 000 — the classic full-flutes registration.
            ReedKind::DrawbarOrgan => [8.0, 8.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            // 888 800 008 — bars out for bite plus the 1' screamer.
            ReedKind::RockOrgan => [8.0, 8.0, 8.0, 8.0, 0.0, 0.0, 0.0, 0.0, 8.0],
            _ => [8.0, 8.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        };
        ReedParams {
            kind,
            level: 0.8,
            drawbars,
            percussion_on: matches!(kind, ReedKind::RockOrgan),
            percussion_harmonic: 3,
            percussion_decay: 0.22,
            percussion_level: 0.7,
            key_click: if s.family == Family::Tonewheel {
                0.5
            } else {
                0.0
            },
            rotary_on: true,
            rotary_fast: matches!(kind, ReedKind::RockOrgan),
            rotary_slow_hz: 0.8,
            rotary_fast_hz: 6.9,
            rotary_depth: 0.4,
            musette_detune: s.musette_default,
            breath: s.breath_default,
            // ⛔⛔ **0.5 FOR EVERY KIND IS WHY A HARMONICA AND A MELODICA
            // MEASURED ONE PER CENT APART.** Mike, 2026-09-01: *"the Melodica
            // and the Harmonica for all genres all sound pretty much the
            // same"* — and after `apply()` was fixed to call this function at
            // all, they still did: **2,193 Hz against 2,173 Hz**.
            //
            // Their specs plainly differ — `saw_mix` 0.35 against 0.55,
            // `pulse_width` 0.47 against 0.30, body peaks at 700/1900 Hz
            // against 550/1500. Probing what actually reached the output
            // settled which of those mattered: dropping `breath` from 0.55 to
            // 0.05 moved the harmonica only 2,197 → 2,024 and the melodica
            // 2,392 → 2,060, and **the gap between them never opened** at any
            // setting. `brightness` is what drives the tone stage, it was the
            // same 0.5 for all eleven kinds, and the spec differences were
            // being swamped underneath it.
            //
            // ▶ So it is per kind now, from how the instrument is actually
            // voiced: a harmonica is nasal and mid-forward, a melodica softer
            // and thinner, a harmonium darker still.
            brightness: s.brightness_default,
            drive: 0.0,
            vibrato: s.vibrato_default,
            attack: s.attack,
            release: s.release,
        }
    }
}

impl Default for ReedParams {
    fn default() -> Self {
        ReedParams::for_kind(ReedKind::DrawbarOrgan)
    }
}

// ---------------------------------------------------------------------------
// Physical constants
// ---------------------------------------------------------------------------

/// Drawbar footage ratios. Critically these are *equal-tempered* scale degrees,
/// not integer harmonics: a Hammond derives every drawbar from the same 91-wheel
/// generator, so the fifth is 2^(7/12) = 1.4983 rather than 1.5 and the 1-3/5'
/// is 2^(28/12) = 5.0397, about 14 cents sharp of the true fifth harmonic.
const DRAWBAR_RATIOS: [f32; 9] = [
    0.5,     // 16'     sub-fundamental
    1.49831, // 5-1/3'  sub-third (a fifth above the fundamental)
    1.0,     // 8'      fundamental
    2.0,     // 4'
    2.99661, // 2-2/3'
    4.0,     // 2'
    5.03968, // 1-3/5'
    5.99323, // 1-1/3'
    8.0,     // 1'
];

/// Highest and lowest tonewheel frequencies on a Hammond generator. Drawbars
/// that run off either end fold back an octave — this is a real feature of the
/// instrument and it doubles as a guaranteed anti-alias guard.
const TOP_WHEEL_HZ: f32 = 5924.0;
const BOTTOM_WHEEL_HZ: f32 = 32.7;

/// Pipe-organ principal chorus: rank footages plus the flue pipes' own upper
/// harmonics folded in. Fifth-based ranks use equal temperament, as an organ is
/// tuned, so the mixture beats gently against the fundamental's true harmonics.
const PIPE_RANKS: [(f32, f32); 10] = [
    (1.0, 1.00),     // Principal 8'
    (2.0, 0.55),     // Octave 4' + principal's 2nd harmonic
    (2.99661, 0.34), // Twelfth 2-2/3'
    (4.0, 0.40),     // Fifteenth 2'
    (5.0, 0.07),     // principal 5th harmonic
    (5.99323, 0.20), // Mixture 1-1/3'
    (8.0, 0.22),     // Mixture 1'
    (10.0, 0.05),
    (11.98646, 0.09),
    (16.0, 0.07),
];

const MAX_PARTIALS: usize = 12;
const MAX_REEDS: usize = 3;
const MAX_BODY: usize = 5;

/// Highest partial frequency, as a fraction of the sample rate, that any
/// generator here is allowed to run at. A partial that would land above this is
/// *silenced*, never clamped: clamping turns an inaudible-anyway partial into a
/// loud one at completely the wrong pitch. The margin below 0.5 leaves room for
/// vibrato, wind wobble and pressure bend to push the increment up without the
/// per-sample clamp ever biting.
const MAX_INC: f32 = 0.43;

// Cabinet / formant resonances. Fixed in Hz — these never track the played note,
// which is exactly what makes a low accordion note and a high one sound like the
// same instrument.

/// Leslie cabinet: wooden box plus the horn driver's midrange peak and rolloff.
const BODY_DRAWBAR: [BodyPeak; 4] = [
    BodyPeak {
        freq: 260.0,
        q: 1.0,
        gain_db: 2.5,
    },
    BodyPeak {
        freq: 730.0,
        q: 1.2,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 1900.0,
        q: 1.4,
        gain_db: 2.0,
    },
    BodyPeak {
        freq: 4200.0,
        q: 0.8,
        gain_db: -5.0,
    },
];

/// Same cabinet, driven hard: more midrange honk.
const BODY_ROCK: [BodyPeak; 4] = [
    BodyPeak {
        freq: 220.0,
        q: 1.0,
        gain_db: 2.0,
    },
    BodyPeak {
        freq: 900.0,
        q: 1.4,
        gain_db: 4.5,
    },
    BodyPeak {
        freq: 2400.0,
        q: 1.6,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 5000.0,
        q: 0.8,
        gain_db: -4.0,
    },
];

/// A stone room: broad, low-Q modes well below the pipework.
const BODY_CHURCH: [BodyPeak; 4] = [
    BodyPeak {
        freq: 55.0,
        q: 0.7,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 120.0,
        q: 0.8,
        gain_db: 2.0,
    },
    BodyPeak {
        freq: 340.0,
        q: 0.9,
        gain_db: 2.5,
    },
    BodyPeak {
        freq: 1100.0,
        q: 0.8,
        gain_db: 1.5,
    },
];

/// Accordion: the cassotto chamber and grille give strong, narrow nasal formants.
const BODY_ACCORDION: [BodyPeak; 4] = [
    BodyPeak {
        freq: 400.0,
        q: 2.0,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 950.0,
        q: 2.5,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 2100.0,
        q: 3.0,
        gain_db: 6.0,
    },
    BodyPeak {
        freq: 3300.0,
        q: 3.0,
        gain_db: 3.0,
    },
];

/// Bandoneon: bigger, all-wood box — same idea, lower and softer.
const BODY_BANDONEON: [BodyPeak; 4] = [
    BodyPeak {
        freq: 300.0,
        q: 1.8,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 720.0,
        q: 2.4,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 1600.0,
        q: 2.8,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 2900.0,
        q: 2.5,
        gain_db: 1.5,
    },
];

/// Harmonium: large furniture-sized cabinet, dark and boxy.
const BODY_HARMONIUM: [BodyPeak; 4] = [
    BodyPeak {
        freq: 180.0,
        q: 1.4,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 520.0,
        q: 1.8,
        gain_db: 3.5,
    },
    BodyPeak {
        freq: 1250.0,
        q: 2.2,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 2600.0,
        q: 1.0,
        gain_db: -3.0,
    },
];

/// Harmonica: tiny comb, cover plates and cupped hands — a hard 1.9 kHz formant.
const BODY_HARMONICA: [BodyPeak; 4] = [
    BodyPeak {
        freq: 700.0,
        q: 1.8,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 1900.0,
        q: 3.5,
        gain_db: 7.0,
    },
    BodyPeak {
        freq: 3100.0,
        q: 3.5,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 4600.0,
        q: 2.5,
        gain_db: 2.0,
    },
];

/// Melodica: small moulded plastic chamber — thin, bright, no low end.
const BODY_MELODICA: [BodyPeak; 4] = [
    BodyPeak {
        freq: 550.0,
        q: 2.0,
        gain_db: 3.0,
    },
    BodyPeak {
        freq: 1500.0,
        q: 3.0,
        gain_db: 5.0,
    },
    BodyPeak {
        freq: 2800.0,
        q: 3.0,
        gain_db: 4.0,
    },
    BodyPeak {
        freq: 200.0,
        q: 0.7,
        gain_db: -4.0,
    },
];

#[derive(Copy, Clone, PartialEq, Eq)]
enum Family {
    /// Additive tonewheel generator plus drawbars.
    Tonewheel,
    /// Additive pipe ranks with chiff and wind unsteadiness.
    Pipe,
    /// Beating-airflow pulse train through a slot.
    FreeReed,
}

/// Per-kind constants. One `ReedVoice` switches between these so a single voice
/// type serves the whole family.
#[derive(Copy, Clone)]
struct Spec {
    family: Family,
    body: &'static [BodyPeak],
    out_gain: f32,
    /// Whether this instrument ever had a rotary cabinet / percussion tab.
    rotary_allowed: bool,
    percussion_allowed: bool,
    /// Number of reed banks per note and their octave footings.
    reed_count: usize,
    reed_ratio: [f32; MAX_REEDS],
    /// Multiples of `musette_detune` applied to each bank.
    reed_spread: [f32; MAX_REEDS],
    /// Saw / pulse blend of the airflow pulse, and the pulse duty cycle.
    saw_mix: f32,
    pulse_width: f32,
    /// Brightness lowpass, as a multiple of f0: base plus velocity/pressure range.
    tone_base: f32,
    tone_range: f32,
    /// Fixed centre of the breath-noise band and its level.
    breath_hz: f32,
    breath_gain: f32,
    /// Cents the reed flattens as bellows/breath pressure builds.
    bend_cents: f32,
    vibrato_hz: f32,
    vibrato_cents: f32,
    /// Attack transient chiff level (pipe organ wind noise).
    chiff: f32,
    /// Always-on overdrive from the instrument's own amplification.
    drive: f32,
    /// Large room tail (pipe organ only).
    room: bool,
    attack: f32,
    release: f32,
    musette_default: f32,
    breath_default: f32,
    vibrato_default: f32,
    /// Depth of the **amplitude** tremolo carried on the vibrato LFO, 0..1.
    ///
    /// ⛔⛔ **A FREE REED'S VIBRATO IS NOT ONLY PITCH.** Mike, 2026-09-01: *"The
    /// harmonica still doesn't sound real."* The voice modulated pitch by
    /// `vibrato_cents` and nothing else, so a held harmonica note measured
    /// **0.2% amplitude modulation** — a flat, dead tone. What a player actually
    /// does is cup and open their hands around the instrument, which is a
    /// *loudness* wobble; the throat vibrato that goes with it is likewise
    /// mostly amplitude. Pitch alone cannot make either sound played.
    ///
    /// ⚠ **Per kind, because the gesture belongs to the instrument.** Hand
    /// tremolo is the harmonica's signature and a melodica has no hands free to
    /// do it — it is blown through a mouthpiece while both hands hold the keys.
    tremolo_default: f32,
    /// How bright the instrument is voiced, 0..1 — the tone stage reads this.
    ///
    /// ⛔ **Per kind, and it was not.** `for_kind` set 0.5 for all eleven, which
    /// pinned every free reed to the same spectral centroid however different
    /// their bodies and waveshapes were. See the header on `for_kind`.
    brightness_default: f32,
}

const fn spec(kind: ReedKind) -> Spec {
    // Shared skeleton; each arm overrides what matters.
    const BASE: Spec = Spec {
        family: Family::FreeReed,
        body: &BODY_ACCORDION,
        out_gain: 0.6,
        rotary_allowed: false,
        percussion_allowed: false,
        reed_count: 1,
        reed_ratio: [1.0, 1.0, 1.0],
        reed_spread: [0.0, 0.0, 0.0],
        saw_mix: 0.6,
        pulse_width: 0.3,
        tone_base: 4.0,
        tone_range: 14.0,
        breath_hz: 1800.0,
        breath_gain: 0.12,
        bend_cents: 6.0,
        vibrato_hz: 5.0,
        vibrato_cents: 12.0,
        chiff: 0.0,
        drive: 0.0,
        room: false,
        attack: 0.035,
        release: 0.06,
        musette_default: 0.0,
        breath_default: 0.2,
        vibrato_default: 0.0,
        tremolo_default: 0.0,
        brightness_default: 0.5,
    };
    match kind {
        ReedKind::DrawbarOrgan => Spec {
            family: Family::Tonewheel,
            body: &BODY_DRAWBAR,
            out_gain: 0.62,
            rotary_allowed: true,
            percussion_allowed: true,
            // A tonewheel is a sine: no reed pulse, no brightness filter.
            tone_base: 1000.0,
            tone_range: 0.0,
            bend_cents: 0.0,
            // The Hammond scanner vibrato runs at ~6.9 Hz.
            vibrato_hz: 6.9,
            vibrato_cents: 22.0,
            drive: 0.06,
            attack: 0.003,
            release: 0.012,
            breath_default: 0.0,
            brightness_default: 0.50,
            ..BASE
        },
        ReedKind::RockOrgan => Spec {
            family: Family::Tonewheel,
            body: &BODY_ROCK,
            out_gain: 0.5,
            rotary_allowed: true,
            percussion_allowed: true,
            tone_base: 1000.0,
            tone_range: 0.0,
            bend_cents: 0.0,
            vibrato_hz: 6.9,
            vibrato_cents: 22.0,
            drive: 0.45,
            attack: 0.002,
            release: 0.010,
            breath_default: 0.0,
            brightness_default: 0.62,
            ..BASE
        },
        ReedKind::ChurchOrgan => Spec {
            family: Family::Pipe,
            body: &BODY_CHURCH,
            out_gain: 0.55,
            tone_base: 1000.0,
            tone_range: 0.0,
            bend_cents: 0.0,
            breath_hz: 3000.0,
            vibrato_hz: 4.3,
            vibrato_cents: 5.0,
            chiff: 0.5,
            room: true,
            attack: 0.055,
            release: 0.09,
            breath_default: 0.5,
            brightness_default: 0.40,
            ..BASE
        },
        // Three reed banks (M-M-H): two 8' banks beating against each other plus
        // a 4' on top. French musette runs 15-25 cents wide.
        ReedKind::Accordion => Spec {
            body: &BODY_ACCORDION,
            out_gain: 1.20,
            reed_count: 3,
            reed_ratio: [1.0, 1.0, 2.0],
            reed_spread: [-1.0, 1.0, 0.35],
            saw_mix: 0.6,
            pulse_width: 0.28,
            tone_base: 5.0,
            tone_range: 16.0,
            bend_cents: 7.0,
            vibrato_hz: 4.6,
            vibrato_cents: 10.0,
            attack: 0.030,
            release: 0.055,
            musette_default: 16.0,
            breath_default: 0.15,
            brightness_default: 0.52,
            vibrato_default: 0.22,
            tremolo_default: 0.22,
            ..BASE
        },
        ReedKind::Bandoneon => Spec {
            body: &BODY_BANDONEON,
            // Voicing the 16' bank down under the 8' takes weight out, so the
            // makeup keeps this level-matched with the rest of the family.
            out_gain: 1.58,
            reed_count: 3,
            reed_ratio: [1.0, 1.0, 0.5],
            reed_spread: [-0.6, 0.6, 0.2],
            saw_mix: 0.7,
            pulse_width: 0.36,
            tone_base: 4.0,
            tone_range: 12.0,
            bend_cents: 8.0,
            vibrato_hz: 4.0,
            vibrato_cents: 14.0,
            attack: 0.045,
            release: 0.075,
            musette_default: 7.0,
            breath_default: 0.18,
            brightness_default: 0.46,
            vibrato_default: 0.16,
            tremolo_default: 0.16,
            ..BASE
        },
        // Pumped by foot bellows: slow to speak, dark, and effectively a drone.
        ReedKind::Harmonium => Spec {
            body: &BODY_HARMONIUM,
            out_gain: 1.64,
            reed_count: 2,
            reed_ratio: [1.0, 2.0, 1.0],
            reed_spread: [-0.3, 0.3, 0.0],
            saw_mix: 0.5,
            pulse_width: 0.42,
            tone_base: 3.0,
            tone_range: 9.0,
            bend_cents: 9.0,
            vibrato_hz: 3.2,
            vibrato_cents: 8.0,
            attack: 0.075,
            release: 0.10,
            musette_default: 4.0,
            breath_default: 0.22,
            brightness_default: 0.32,
            vibrato_default: 0.06,
            tremolo_default: 0.04,
            ..BASE
        },
        // Single reed, but the player's breath is a huge part of the sound and
        // draw-bending pulls the pitch down by up to a semitone.
        ReedKind::Harmonica => Spec {
            body: &BODY_HARMONICA,
            out_gain: 0.58,
            reed_count: 1,
            saw_mix: 0.35,
            // Near-square: the harmonica's hollow, odd-harmonic-heavy nasality.
            pulse_width: 0.47,
            tone_base: 5.0,
            tone_range: 18.0,
            breath_hz: 2200.0,
            breath_gain: 0.30,
            bend_cents: 20.0,
            vibrato_hz: 5.8,
            vibrato_cents: 28.0,
            attack: 0.028,
            release: 0.05,
            breath_default: 0.55,
            vibrato_default: 0.45,
            brightness_default: 0.64,
            tremolo_default: 0.45,
            ..BASE
        },
        ReedKind::Melodica => Spec {
            body: &BODY_MELODICA,
            out_gain: 1.02,
            reed_count: 1,
            saw_mix: 0.55,
            pulse_width: 0.3,
            tone_base: 5.0,
            tone_range: 15.0,
            breath_hz: 2600.0,
            breath_gain: 0.20,
            bend_cents: 12.0,
            vibrato_hz: 5.2,
            vibrato_cents: 10.0,
            attack: 0.022,
            release: 0.045,
            breath_default: 0.35,
            brightness_default: 0.38,
            vibrato_default: 0.08,
            tremolo_default: 0.05,
            ..BASE
        },
    }
}

// ---------------------------------------------------------------------------
// Cheap primitives (no transcendentals on the audio thread)
// ---------------------------------------------------------------------------

/// Sine of a phase given in turns. Parabolic approximation with the standard
/// correction term; |error| < 1e-3, no branches on magnitude, never NaN.
#[inline]
fn fast_sin(p: f32) -> f32 {
    let x = p - (p + 0.5).floor(); // wrap into [-0.5, 0.5)
    let y = 8.0 * x - 16.0 * x * x.abs();
    0.225 * (y * y.abs() - y) + y
}

/// PolyBLEP correction for a discontinuity at phase 0 / 1.
#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if dt <= 1e-9 {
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

/// Soft clip, unity at |x| = 1 and bounded by (1+k)/k everywhere.
#[inline]
fn soft_clip(x: f32, k: f32) -> f32 {
    x * (1.0 + k) / (1.0 + k * x.abs())
}

/// Small cent offsets to a frequency ratio. First-order expansion of
/// 2^(c/1200); error under 0.02 cents for |c| < 100, and no `powf` per sample.
#[inline]
fn cents_approx(c: f32) -> f32 {
    1.0 + c * 5.7762e-4
}

/// Replace a non-finite parameter with a safe fallback. Hosts, preset
/// randomisers and modulation matrices do hand over NaN/Inf occasionally, and a
/// single bad value must degrade to a sane sound rather than take the note out.
#[inline]
fn fin(x: f32, fallback: f32) -> f32 {
    if x.is_finite() {
        x
    } else {
        fallback
    }
}

/// Hammond drawbar taps: `10^((n - 8) * 0.15)`, i.e. about 3 dB between adjacent
/// bars with 8 as unity and 0 fully off. Tabulated rather than evaluated,
/// because a player riding the drawbars makes `p.drawbars` differ every single
/// sample — computing nine `powf`s per sample per voice is a realtime hazard,
/// and the dirty-check that was supposed to prevent it is exactly what a
/// drawbar sweep defeats.
const DRAWBAR_TAPS: [f32; 9] = [
    0.0,
    0.089_125_1,
    0.125_892_5,
    0.177_827_9,
    0.251_188_6,
    0.354_813_4,
    0.501_187_2,
    0.707_945_8,
    1.0,
];

/// Hammond drawbar position (0..8) to linear gain, interpolated between taps so
/// automation does not step.
#[inline]
fn drawbar_gain(v: f32) -> f32 {
    let n = fin(v, 0.0).clamp(0.0, 8.0);
    let i = n as usize;
    if i >= 8 {
        return 1.0;
    }
    let f = n - i as f32;
    DRAWBAR_TAPS[i] + (DRAWBAR_TAPS[i + 1] - DRAWBAR_TAPS[i]) * f
}

// ---------------------------------------------------------------------------
// Voice
// ---------------------------------------------------------------------------

/// A single organ / free-reed note.
pub struct ReedVoice {
    sr: f32,
    spec: Spec,
    active: bool,
    gate: bool,
    age: u32,
    tail: u32,
    max_tail: u32,
    vel: f32,
    f0: f32,

    // Amplitude / pressure envelope. Organs hold flat; reeds ramp with pressure.
    env: f32,
    atk_scale: f32,
    lvl_jitter: f32,

    // Additive bank (tonewheel drawbars or pipe ranks).
    n_add: usize,
    add_phase: [f32; MAX_PARTIALS],
    add_inc: [f32; MAX_PARTIALS],
    add_gain: [f32; MAX_PARTIALS],
    add_delay: [u32; MAX_PARTIALS],
    add_ratio: [f32; MAX_PARTIALS],
    /// 0 for a partial that would land above [`MAX_INC`], 1 otherwise. Kept
    /// separate from `add_gain` so drawbar automation can rewrite the gains
    /// without losing the anti-alias mute.
    add_mask: [f32; MAX_PARTIALS],
    add_norm: f32,

    // Hammond percussion tap.
    perc_phase: f32,
    perc_inc: f32,
    perc_env: f32,
    perc_decay: f32,

    // Key click (contact bounce) and pipe chiff.
    click_env: f32,
    click_decay: f32,
    release_click: f32,
    click_hp: Biquad,
    chiff_env: f32,
    chiff_decay: f32,
    chiff_bp: Biquad,

    // Free-reed banks.
    n_reed: usize,
    reed_phase: [f32; MAX_REEDS],
    reed_inc: [f32; MAX_REEDS],
    reed_amp: [f32; MAX_REEDS],
    reed_delay: [u32; MAX_REEDS],
    reed_jitter: [f32; MAX_REEDS],
    breath_bp: Biquad,
    /// Pitch multiplier from the wheel. 1.0 is unbent.
    ///
    /// ⚠ **`wheel_bend`, not `bend`, and the name is load-bearing.** This file
    /// already has a `bend`: a free reed goes *flat* as bellows pressure rises,
    /// and `spec.bend_cents` is that physical behaviour. Two different pitch
    /// bends under one name in one file is a mistake waiting to be made.
    ///
    /// ⚠ **Multiplied into `pmod`** at each of the three render paths, which is
    /// already the per-sample pitch multiplier vibrato and the pressure bend
    /// ride on. Nothing else in the engine needs to know.
    wheel_bend: f32,

    // Pressure-dependent brightness (two cascaded one-poles, coefficient in
    // [0,1] by construction so it cannot go unstable at any rate).
    lp_a: f32,
    lp_b: f32,

    // DC blocker — the airflow pulse train is strongly asymmetric.
    dc_x: f32,
    dc_y: f32,
    dc_r: f32,

    // Fixed body/formant resonances.
    n_body: usize,
    body: [Biquad; MAX_BODY],

    // Rotary cabinet: Doppler delay plus amplitude lobe.
    rot_line: DelayLine,
    rot_phase: f32,
    rot_rate: f32,
    rot_base: f32,
    rot_depth: f32,

    // Pipe-organ room.
    room_a: DelayLine,
    room_b: DelayLine,
    room_lp_a: OnePole,
    room_lp_b: OnePole,
    room_da: f32,
    room_db: f32,

    // Modulation.
    vib_phase: f32,
    vib_rate: f32,
    wob_a: f32,
    wob_b: f32,
    wob_inc_a: f32,
    wob_inc_b: f32,

    nz: u32,

    // Recompute guards so per-sample code stays free of `powf`.
    cached_drawbars: [f32; 9],
    cached_musette: f32,
}

impl ReedVoice {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.clamp(8000.0, 384_000.0);
        let mut v = ReedVoice {
            sr,
            spec: spec(ReedKind::DrawbarOrgan),
            active: false,
            gate: false,
            age: 0,
            tail: 0,
            max_tail: 0,
            vel: 0.8,
            f0: 220.0,
            env: 0.0,
            atk_scale: 1.0,
            lvl_jitter: 1.0,
            n_add: 0,
            add_phase: [0.0; MAX_PARTIALS],
            add_inc: [0.0; MAX_PARTIALS],
            add_gain: [0.0; MAX_PARTIALS],
            add_delay: [0; MAX_PARTIALS],
            add_ratio: [1.0; MAX_PARTIALS],
            add_mask: [1.0; MAX_PARTIALS],
            add_norm: 1.0,
            perc_phase: 0.0,
            perc_inc: 0.0,
            perc_env: 0.0,
            perc_decay: 0.99,
            click_env: 0.0,
            click_decay: 0.9,
            release_click: 0.0,
            click_hp: Biquad::default(),
            chiff_env: 0.0,
            chiff_decay: 0.99,
            chiff_bp: Biquad::default(),
            n_reed: 0,
            reed_phase: [0.0; MAX_REEDS],
            reed_inc: [0.0; MAX_REEDS],
            reed_amp: [0.0; MAX_REEDS],
            reed_delay: [0; MAX_REEDS],
            reed_jitter: [0.0; MAX_REEDS],
            breath_bp: Biquad::default(),
            wheel_bend: 1.0,
            lp_a: 0.0,
            lp_b: 0.0,
            dc_x: 0.0,
            dc_y: 0.0,
            dc_r: 0.999,
            n_body: 0,
            body: [Biquad::default(); MAX_BODY],
            rot_line: DelayLine::new(4),
            rot_phase: 0.0,
            rot_rate: 0.8,
            rot_base: 100.0,
            rot_depth: 20.0,
            room_a: DelayLine::new(4),
            room_b: DelayLine::new(4),
            room_lp_a: OnePole::default(),
            room_lp_b: OnePole::default(),
            room_da: 100.0,
            room_db: 150.0,
            vib_phase: 0.0,
            vib_rate: 5.0,
            wob_a: 0.0,
            wob_b: 0.0,
            wob_inc_a: 0.0,
            wob_inc_b: 0.0,
            nz: 0x1234_5678,
            cached_drawbars: [-1.0; 9],
            cached_musette: -1.0,
        };
        v.alloc(sr);
        v
    }

    /// (Re)allocate the delay lines and derive rate-dependent constants.
    fn alloc(&mut self, sr: f32) {
        self.sr = sr;
        // Leslie horn: ~12 ms of line is plenty for a 3 ms tap plus Doppler swing.
        self.rot_line = DelayLine::new((sr * 0.012) as usize + 8);
        // Stone room: two damped combs at 29 / 43 ms.
        self.room_a = DelayLine::new((sr * 0.05) as usize + 8);
        self.room_b = DelayLine::new((sr * 0.05) as usize + 8);
        self.rot_base = sr * 0.003;
        // Horn tip speed ~7.6 m/s at 400 rpm gives a Doppler shift near 2.2%;
        // that needs d(delay)/dt = 0.022, i.e. 0.52 ms of swing at 6.9 Hz.
        self.rot_depth = sr * 0.00052;
        self.room_da = sr * 0.029;
        self.room_db = sr * 0.043;
        self.room_lp_a.set_cutoff(3200.0, sr);
        self.room_lp_b.set_cutoff(2400.0, sr);
        // 20 Hz DC blocker.
        self.dc_r = (1.0 - 2.0 * core::f32::consts::PI * 20.0 / sr).clamp(0.9, 0.99995);
        self.reset();
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.clamp(8000.0, 384_000.0);
        if (sr - self.sr).abs() > 0.5 || self.rot_line.len() < 16 {
            self.alloc(sr);
        }
    }

    /// Bend every wheel, pipe and reed to `ratio` x the played pitch.
    pub fn set_bend(&mut self, ratio: f32) {
        if ratio.is_finite() && ratio > 0.0 {
            self.wheel_bend = ratio;
        }
    }

    pub fn note_on(&mut self, freq_hz: f32, velocity: f32, p: &ReedParams, rng: &mut Rng) {
        self.reset();
        self.spec = spec(p.kind);
        let s = self.spec;
        let sr = self.sr;
        self.f0 = if freq_hz.is_finite() {
            freq_hz.clamp(16.0, 8000.0)
        } else {
            220.0
        };
        self.vel = fin(velocity, 0.8).clamp(0.0, 1.0);
        self.active = true;
        self.gate = true;
        self.nz = 0x9E37_79B9 ^ (rng.next_u32() | 1);

        // Per-note randomness: nothing about a real instrument repeats exactly.
        self.lvl_jitter = 1.0 + rng.bipolar() * 0.05;
        self.atk_scale = 1.0 + rng.bipolar() * 0.18;
        self.vib_rate = s.vibrato_hz * (1.0 + rng.bipolar() * 0.12);
        self.vib_phase = rng.next_f32();

        // Body resonances.
        self.n_body = s.body.len().min(MAX_BODY);
        for i in 0..self.n_body {
            let b = s.body[i];
            self.body[i].peaking(b.freq, b.q, b.gain_db, sr);
        }

        // Attack transients.
        self.click_hp.highpass(1400.0, 0.7, sr);
        self.chiff_bp.bandpass(s.breath_hz.max(1200.0), 1.1, sr);
        self.breath_bp.bandpass(s.breath_hz, 0.9, sr);
        self.click_decay = decay_coeff(0.004, sr);
        self.chiff_decay = decay_coeff(0.055, sr);
        // A harder key strike bounces the contacts more — that is the Hammond's
        // only real velocity response, and it is a brightness response.
        let click = fin(p.key_click, 0.0).clamp(0.0, 1.0);
        self.click_env = click * (0.35 + 0.65 * self.vel) * 0.9;
        // The contacts break on release too, a little softer than they make.
        self.release_click = click * 0.35;
        self.chiff_env = s.chiff * fin(p.breath, 0.0).clamp(0.0, 1.0) * (0.4 + 0.6 * self.vel);

        // Wind unsteadiness for the pipe organ (two incommensurate slow drifts).
        self.wob_a = rng.next_f32();
        self.wob_b = rng.next_f32();
        self.wob_inc_a = 3.7 * (1.0 + rng.bipolar() * 0.2) / sr;
        self.wob_inc_b = 0.63 * (1.0 + rng.bipolar() * 0.3) / sr;

        // Rotary starts from a common phase so a chord stays coherent, the way a
        // single physical rotor would.
        self.rot_phase = 0.0;
        self.rot_rate = if p.rotary_fast {
            fin(p.rotary_fast_hz, 6.9)
        } else {
            fin(p.rotary_slow_hz, 0.8)
        }
        .clamp(0.05, 20.0);

        self.max_tail = if s.room {
            (sr * 0.9) as u32
        } else {
            ((sr * 0.004) as u32).max(8)
        };

        match s.family {
            Family::Tonewheel => self.setup_tonewheel(p, rng),
            Family::Pipe => self.setup_pipe(rng),
            Family::FreeReed => self.setup_reed(p, rng),
        }
    }

    fn setup_tonewheel(&mut self, p: &ReedParams, rng: &mut Rng) {
        let sr = self.sr;
        self.n_add = 9;
        let click = fin(p.key_click, 0.0).clamp(0.0, 1.0);
        for (i, &ratio) in DRAWBAR_RATIOS.iter().enumerate() {
            let f = fold_to_generator(self.f0 * ratio);
            // Gear-cutting tolerance: under a cent, but enough to stop the
            // wheels from phase-locking into a buzz.
            let f = f * cents_approx(rng.bipolar() * 0.6);
            self.add_ratio[i] = f / self.f0;
            // Foldback keeps every wheel under 5924 Hz, which is already below
            // Nyquist from 12 kHz up — but `set_sample_rate` accepts 8 kHz, and
            // there a top wheel clamped to 0.49 would sing a semitone-plus flat
            // instead of going quiet. Mute it.
            let inc = f / sr;
            self.add_mask[i] = if inc < MAX_INC { 1.0 } else { 0.0 };
            self.add_inc[i] = inc * self.add_mask[i];
            // The nine bus-bar contacts close up to ~2.5 ms apart; each sine
            // therefore switches on mid-cycle. That step *is* the key click.
            self.add_phase[i] = if click > 0.0 { rng.next_f32() } else { 0.0 };
            self.add_delay[i] = (rng.next_f32() * click * 0.0025 * sr) as u32;
        }
        self.cached_drawbars = [-1.0; 9];
        self.update_drawbars(p);

        if p.percussion_on && self.spec.percussion_allowed {
            let h = if p.percussion_harmonic == 3 { 3.0 } else { 2.0 };
            let f = fold_to_generator(self.f0 * h);
            let inc = f / sr;
            if inc < MAX_INC {
                self.perc_inc = inc;
                self.perc_phase = 0.0;
                self.perc_env =
                    fin(p.percussion_level, 0.7).clamp(0.0, 1.0) * (0.5 + 0.5 * self.vel);
                self.perc_decay = decay_coeff(fin(p.percussion_decay, 0.22).clamp(0.02, 3.0), sr);
            }
        }
    }

    /// Recomputed only when the registration actually moves — the gains
    /// themselves are table lookups, so this is an optimisation rather than a
    /// safety requirement.
    fn update_drawbars(&mut self, p: &ReedParams) {
        if self.cached_drawbars == p.drawbars {
            return;
        }
        self.cached_drawbars = p.drawbars;
        let mut total = 0.0;
        for i in 0..9 {
            let g = drawbar_gain(p.drawbars[i]);
            // Normalise against the registration the player dialled in, not
            // against the subset that survives the anti-alias mute: otherwise
            // muting a wheel makes the remaining ones *louder*, so the same
            // patch changes level with the sample rate.
            total += g;
            self.add_gain[i] = g * self.add_mask[i];
        }
        self.add_norm = normalise(total);
    }

    fn setup_pipe(&mut self, rng: &mut Rng) {
        let sr = self.sr;
        self.n_add = PIPE_RANKS.len().min(MAX_PARTIALS);
        let mut total = 0.0;
        for (i, &(ratio, gain)) in PIPE_RANKS.iter().enumerate().take(self.n_add) {
            let f = self.f0 * ratio;
            let inc = f / sr;
            // A rank that would alias simply is not drawn — and it still counts
            // toward the normalisation, so pulling a rank out of the chorus can
            // only ever make the chorus quieter.
            let audible = inc < MAX_INC;
            self.add_ratio[i] = ratio;
            self.add_inc[i] = if audible { inc } else { 0.0 };
            self.add_gain[i] = if audible { gain } else { 0.0 };
            self.add_phase[i] = rng.next_f32();
            // Big pipes speak slowly, small ones almost at once. A faster key
            // (higher velocity) lets the pallet open quicker.
            let speech =
                0.030 / ratio.max(0.25) * (0.5 + 0.9 * rng.next_f32()) * (1.3 - 0.6 * self.vel);
            self.add_delay[i] = (speech.max(0.0) * sr) as u32;
            total += gain;
        }
        self.add_norm = normalise(total);
    }

    fn setup_reed(&mut self, p: &ReedParams, rng: &mut Rng) {
        let s = self.spec;
        self.n_reed = s.reed_count.clamp(1, MAX_REEDS);
        for i in 0..self.n_reed {
            // Reeds are hand-filed: even a "straight" bank is a couple of cents
            // apart, which is why two accordions never sound identical.
            self.reed_jitter[i] = rng.bipolar() * 2.5;
            self.reed_phase[i] = rng.next_f32();
            self.reed_delay[i] = (rng.next_f32() * 0.008 * self.sr) as u32;
            // Banks off the unison sit lower in the mix. The 16' especially:
            // voiced level with the 8' it wins the fundamental outright and the
            // instrument quietly transposes itself down an octave, which is not
            // what a bandoneon does and not what the player played.
            self.reed_amp[i] = if s.reed_ratio[i] > 1.5 {
                0.55
            } else if s.reed_ratio[i] < 0.75 {
                0.42
            } else {
                1.0
            };
        }
        self.cached_musette = f32::NAN;
        self.update_reed_tuning(p);
    }

    fn update_reed_tuning(&mut self, p: &ReedParams) {
        let d = fin(p.musette_detune, 0.0).clamp(0.0, 60.0);
        if d == self.cached_musette {
            return;
        }
        self.cached_musette = d;
        let s = self.spec;
        let sr = self.sr;
        for i in 0..self.n_reed {
            let cents = d * s.reed_spread[i] + self.reed_jitter[i];
            let f = self.f0 * s.reed_ratio[i] * cents_approx(cents);
            // Above Nyquist a BLEP saw is meaningless; mute the bank rather
            // than clamp it, which would sound it at the wrong pitch.
            let inc = f / sr;
            self.reed_inc[i] = if inc < MAX_INC { inc } else { 0.0 };
        }
    }

    pub fn note_off(&mut self) {
        if self.gate {
            self.gate = false;
            self.click_env = self.click_env.max(self.release_click);
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.gate = false;
        self.age = 0;
        self.tail = 0;
        self.env = 0.0;
        self.n_add = 0;
        self.n_reed = 0;
        self.wheel_bend = 1.0;
        self.add_phase = [0.0; MAX_PARTIALS];
        self.add_gain = [0.0; MAX_PARTIALS];
        self.add_delay = [0; MAX_PARTIALS];
        self.add_mask = [1.0; MAX_PARTIALS];
        self.add_inc = [0.0; MAX_PARTIALS];
        self.reed_inc = [0.0; MAX_REEDS];
        self.perc_inc = 0.0;
        self.reed_phase = [0.0; MAX_REEDS];
        self.perc_env = 0.0;
        self.perc_phase = 0.0;
        self.click_env = 0.0;
        self.release_click = 0.0;
        self.chiff_env = 0.0;
        self.lp_a = 0.0;
        self.lp_b = 0.0;
        self.dc_x = 0.0;
        self.dc_y = 0.0;
        self.rot_phase = 0.0;
        self.vib_phase = 0.0;
        self.cached_drawbars = [-1.0; 9];
        self.cached_musette = f32::NAN;
        self.click_hp.reset();
        self.chiff_bp.reset();
        self.breath_bp.reset();
        for b in &mut self.body {
            b.reset();
        }
        self.rot_line.clear();
        self.room_a.clear();
        self.room_b.clear();
        self.room_lp_a.reset();
        self.room_lp_b.reset();
    }

    #[inline]
    fn noise(&mut self) -> f32 {
        let mut x = self.nz;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.nz = x;
        (x as i32 as f32) * (1.0 / 2_147_483_648.0)
    }

    /// One mono sample.
    pub fn render(&mut self, p: &ReedParams) -> f32 {
        if !self.active {
            return 0.0;
        }
        let sr = self.sr;
        let s = self.spec;
        self.age = self.age.saturating_add(1);

        // --- Pressure / contact envelope. A one-pole approach is exactly how
        // bellows pressure builds; for organs the time constant is a few ms so
        // it is effectively a switch. Coefficient is clamped to [0,1]: stable
        // for any time and any sample rate. ---
        let target = if self.gate { 1.0 } else { 0.0 };
        let t = if self.gate {
            (fin(p.attack, s.attack) * self.atk_scale).clamp(1e-4, 30.0)
        } else {
            fin(p.release, s.release).clamp(1e-4, 30.0)
        };
        let g = (2.2 / (t * sr).max(1.0)).clamp(0.0, 1.0);
        self.env += (target - self.env) * g;
        if !self.gate {
            // A one-pole release never actually reaches zero, and in f32 it
            // stops moving altogether once the per-sample step falls under an
            // ulp — a release of a few hundred seconds (or an Inf arriving from
            // a bad automation curve) pins `env` and the voice is allocated for
            // the lifetime of the process. A linear runout underneath the
            // exponential guarantees termination: it is orders of magnitude
            // smaller than the exponential step everywhere the note is audible,
            // and only takes over below about -30 dB, so the release still has
            // its exponential shape but can never last more than ~8 s.
            self.env = (self.env - 1.0 / (sr * (t * 20.0).clamp(0.1, 8.0))).max(0.0);
        }
        let env = self.env.clamp(0.0, 1.0);

        // --- Modulation shared by every family. ---
        self.vib_phase += self.vib_rate / sr;
        if self.vib_phase >= 1.0 {
            self.vib_phase -= 1.0;
        }
        let vib =
            fast_sin(self.vib_phase) * s.vibrato_cents * fin(p.vibrato, 0.0).clamp(0.0, 1.0) * env;

        let mut x = match s.family {
            Family::Tonewheel => self.render_tonewheel(p, vib),
            Family::Pipe => self.render_pipe(vib),
            Family::FreeReed => self.render_reed(p, env, vib),
        } * env;

        // ⛔ **The amplitude half of a free reed's vibrato.** See
        // `Spec::tremolo_default`: a harmonica is played by cupping and opening
        // the hands, which modulates *loudness*, and modulating only pitch left
        // a held note measuring 0.2% AM where a recorded wind instrument sits
        // between 8% and 14%.
        //
        // ⚠ **A quarter turn behind the pitch, not in phase with it.** The hand
        // closes as the pitch bends and opens after it, and a tremolo locked
        // exactly to the pitch reads as one effect rather than as a player.
        // ⚠ Bounded to ±`depth`, so the peak is `1 + depth` and the voice cannot
        // exceed the headroom `out_gain` was measured against.
        if matches!(s.family, Family::FreeReed) && s.tremolo_default > 0.0 {
            let depth = s.tremolo_default * fin(p.vibrato, 0.0).clamp(0.0, 1.0) * env;
            let quarter = self.vib_phase + 0.25;
            let quarter = if quarter >= 1.0 {
                quarter - 1.0
            } else {
                quarter
            };
            x *= 1.0 + depth * fast_sin(quarter);
        }

        // Attack transients sit outside the amplitude envelope: a key click is a
        // contact arc, not a note, and it is audible before the note speaks.
        if self.click_env > 1e-5 {
            self.click_env *= self.click_decay;
            let n = self.noise();
            x += self.click_hp.process(n) * self.click_env * 0.7;
        }
        if self.chiff_env > 1e-5 {
            self.chiff_env *= self.chiff_decay;
            let n = self.noise();
            x += self.chiff_bp.process(n) * self.chiff_env * 0.5;
        }

        // --- Amplifier / cabinet. ---
        let drive = (s.drive + fin(p.drive, 0.0).clamp(0.0, 1.0) * 1.6).clamp(0.0, 2.0);
        if drive > 1e-3 {
            x = soft_clip(x, drive * 3.0) / (1.0 + drive * 0.35);
        }

        // Everything downstream of here is recursive (body biquads, the rotary
        // line, the room combs) and keeps ringing after `env` has collapsed. An
        // inaudible DC floor keeps those states out of the denormal range, where
        // the FPU stalls hard enough to matter on a realtime thread.
        x += 1e-20;

        for i in 0..self.n_body {
            x = self.body[i].process(x);
        }

        if s.rotary_allowed && p.rotary_on {
            x = self.rotary(p, x);
        }
        if s.room {
            x = self.room(x);
        }

        let mut out = x * s.out_gain * self.lvl_jitter * fin(p.level, 0.8).clamp(0.0, 2.0);

        // --- Voice lifetime. ---
        if !self.gate && self.env < 1.5e-4 && self.perc_env < 1e-4 && self.click_env < 1e-4 {
            self.tail = self.tail.saturating_add(1);
            if self.tail >= self.max_tail {
                self.active = false;
                self.reset();
            }
        }

        if !out.is_finite() {
            // Should be unreachable; if a coefficient ever went bad, drop the
            // voice rather than spraying NaN into the mix.
            self.reset();
            out = 0.0;
        }
        out.clamp(-1.5, 1.5)
    }

    fn render_tonewheel(&mut self, p: &ReedParams, vib_cents: f32) -> f32 {
        self.update_drawbars(p);
        let pmod = cents_approx(vib_cents) * self.wheel_bend;
        let mut sum = 0.0;
        for i in 0..self.n_add {
            if self.age < self.add_delay[i] || self.add_gain[i] <= 0.0 {
                continue;
            }
            self.add_phase[i] += self.add_inc[i] * pmod;
            if self.add_phase[i] >= 1.0 {
                self.add_phase[i] -= 1.0;
            }
            sum += self.add_gain[i] * fast_sin(self.add_phase[i]);
        }
        let mut out = sum * self.add_norm;

        if self.perc_env > 1e-4 {
            self.perc_phase += self.perc_inc * pmod;
            if self.perc_phase >= 1.0 {
                self.perc_phase -= 1.0;
            }
            out += fast_sin(self.perc_phase) * self.perc_env * 0.8;
            self.perc_env *= self.perc_decay;
        }

        // Tonewheel leakage: adjacent generators bleed into every bus bar and
        // give a Hammond its soft, slightly gritty floor. Real leakage sits
        // around -50 dB, so keep it well under the wheels.
        let n = self.noise();
        out += n * 0.0025;
        out
    }

    fn render_pipe(&mut self, vib_cents: f32) -> f32 {
        // Wind supply is never perfectly steady; a few cents of slow drift keeps
        // the ranks from sounding like a frozen additive bank.
        self.wob_a += self.wob_inc_a;
        if self.wob_a >= 1.0 {
            self.wob_a -= 1.0;
        }
        self.wob_b += self.wob_inc_b;
        if self.wob_b >= 1.0 {
            self.wob_b -= 1.0;
        }
        let wob = fast_sin(self.wob_a) * 1.6 + fast_sin(self.wob_b) * 2.6;
        let pmod = cents_approx(vib_cents + wob) * self.wheel_bend;

        let mut sum = 0.0;
        for i in 0..self.n_add {
            if self.age < self.add_delay[i] || self.add_gain[i] <= 0.0 {
                continue;
            }
            self.add_phase[i] += self.add_inc[i] * pmod;
            if self.add_phase[i] >= 1.0 {
                self.add_phase[i] -= 1.0;
            }
            sum += self.add_gain[i] * fast_sin(self.add_phase[i]);
        }
        sum * self.add_norm
    }

    fn render_reed(&mut self, p: &ReedParams, env: f32, vib_cents: f32) -> f32 {
        self.update_reed_tuning(p);
        let s = self.spec;
        // Blowing harder makes the reed slam the slot shut more abruptly, which
        // enriches the spectrum: brighter, not louder. Most of that lives in the
        // pressure-dependent lowpass below; the duty cycle only creeps, because
        // swinging it far parks the pulse's spectral null on a low harmonic and
        // guts the tone.
        let press = env * (0.35 + 0.65 * self.vel);
        let w = (s.pulse_width * (1.0 - 0.06 * press)).clamp(0.05, 0.95);
        let saw_mix = s.saw_mix.clamp(0.0, 1.0);

        // A free reed goes *flat* as pressure rises — the opposite of a beating
        // reed. The tongue is filed to sound true at normal playing pressure
        // (NOMINAL below), so the note starts sharp and sags into tune while the
        // bellows come up, and leaning on it pulls it under.
        const NOMINAL: f32 = 0.55;
        let bend = -s.bend_cents * (press - NOMINAL);
        // ⚠ `bend` here is the reed's own pressure sag; `wheel_bend` is the
        // producer's wheel. See the field.
        let pmod = cents_approx(vib_cents + bend) * self.wheel_bend;

        let mut sum = 0.0;
        for i in 0..self.n_reed {
            if self.age < self.reed_delay[i] {
                continue;
            }
            let dt = (self.reed_inc[i] * pmod).clamp(0.0, 0.45);
            if dt <= 1e-9 {
                continue;
            }
            let mut ph = self.reed_phase[i] + dt;
            if ph >= 1.0 {
                ph -= 1.0;
            }
            self.reed_phase[i] = ph;

            let saw = 2.0 * ph - 1.0 - poly_blep(ph, dt);
            let mut pul = if ph < w { 1.0 } else { -1.0 };
            pul += poly_blep(ph, dt);
            let mut t2 = ph - w;
            if t2 < 0.0 {
                t2 += 1.0;
            }
            pul -= poly_blep(t2, dt);
            sum += (saw * saw_mix + pul * (1.0 - saw_mix)) * self.reed_amp[i];
        }
        let mut x = sum / self.n_reed.max(1) as f32;

        // Breath / air rush past the reed plate.
        let br = fin(p.breath, 0.0).clamp(0.0, 1.0) * s.breath_gain;
        if br > 1e-4 {
            let n = self.noise();
            x += self.breath_bp.process(n) * br * (0.3 + 0.7 * press) * 1.6;
        }

        // Pressure- and velocity-dependent brightness. Coefficient is a clamped
        // one-pole gain, so it is unconditionally stable at any sample rate.
        let cut = self.f0
            * (s.tone_base
                + s.tone_range * press * (0.3 + 1.4 * fin(p.brightness, 0.5).clamp(0.0, 1.0)));
        let gc =
            (core::f32::consts::TAU * cut.clamp(60.0, self.sr * 0.42) / self.sr).clamp(0.0, 1.0);
        self.lp_a += (x - self.lp_a) * gc;
        self.lp_b += (self.lp_a - self.lp_b) * gc;
        x = self.lp_b;

        // The pulse train is asymmetric; strip the DC it carries.
        let y = x - self.dc_x + self.dc_r * self.dc_y;
        self.dc_x = x;
        self.dc_y = y;
        y * 0.9
    }

    /// Leslie: amplitude lobe as the horn sweeps past plus the Doppler shift
    /// from its tip speed, realised as a modulated fractional delay.
    fn rotary(&mut self, p: &ReedParams, x: f32) -> f32 {
        let target = if p.rotary_fast {
            fin(p.rotary_fast_hz, 6.9)
        } else {
            fin(p.rotary_slow_hz, 0.8)
        }
        .clamp(0.05, 20.0);
        // The rotor has real inertia: about a second to change speed.
        self.rot_rate += (target - self.rot_rate) / self.sr.max(1.0);

        self.rot_phase += self.rot_rate / self.sr;
        if self.rot_phase >= 1.0 {
            self.rot_phase -= 1.0;
        }
        let sn = fast_sin(self.rot_phase);
        let depth = fin(p.rotary_depth, 0.4).clamp(0.0, 1.0);

        self.rot_line.write(x);
        let d = (self.rot_base + self.rot_depth * depth * 2.5 * sn)
            .clamp(2.0, (self.rot_line.len() - 3) as f32);
        let y = self.rot_line.read(d);

        // Second harmonic in the lobe: the horn is directional, so the level
        // rises sharply as the mouth swings toward the listener.
        let s2 = fast_sin(self.rot_phase * 2.0);
        let lobe = ((sn + 0.25 * s2) / 1.25).clamp(-1.0, 1.0);
        let am = 1.0 - depth * 0.5 * (1.0 - lobe);
        y * am.clamp(0.05, 1.0)
    }

    /// Two damped combs standing in for a large stone room. Feedback is fixed
    /// below 0.6 and passes through a lowpass of gain <= 1, so the loop gain is
    /// provably < 1 at every rate.
    fn room(&mut self, x: f32) -> f32 {
        let send = x * 0.5;
        let a = self.room_a.read(self.room_da);
        let b = self.room_b.read(self.room_db);
        let da = self.room_lp_a.process(a);
        let db = self.room_lp_b.process(b);
        self.room_a.write(send + da * 0.55);
        self.room_b.write(send + db * 0.48);
        x + 0.28 * (a + b) * 0.5
    }
}

/// Per-sample multiplier for an exponential fall to -60 dB in `t` seconds.
/// Clamped into [0,1) so it can only ever decay.
fn decay_coeff(t: f32, sr: f32) -> f32 {
    (1.0 - (6.9 / (t.max(1e-4) * sr).max(1.0))).clamp(0.0, 0.999_99)
}

/// Normalising gain for a bank of `total` summed partial amplitudes. Halfway
/// between "worst-case in-phase sum" and "random-phase sqrt sum": adding stops
/// still gets louder, but the peak stays inside the headroom budget.
fn normalise(total: f32) -> f32 {
    let t = total.max(1e-4);
    1.0 / (0.6 * t + 0.4 * t.sqrt())
}

/// Fold a requested tonewheel frequency into the range the generator actually
/// covers (32.7 Hz .. 5924 Hz), an octave at a time. This is genuine Hammond
/// behaviour at both ends of the keyboard and it also guarantees the result is
/// below Nyquist at 44.1 kHz and above.
fn fold_to_generator(f: f32) -> f32 {
    let mut f = if f.is_finite() {
        f.abs().max(1.0)
    } else {
        220.0
    };
    let mut guard = 0;
    while f > TOP_WHEEL_HZ && guard < 16 {
        f *= 0.5;
        guard += 1;
    }
    guard = 0;
    while f < BOTTOM_WHEEL_HZ && guard < 16 {
        f *= 2.0;
        guard += 1;
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::dominant_bin;

    fn render(kind: ReedKind, f0: f32, sr: f32, n: usize, off_at: Option<usize>) -> Vec<f32> {
        let mut p = ReedParams::for_kind(kind);
        p.level = 1.0;
        let mut v = ReedVoice::new(sr);
        let mut rng = Rng::new(0xBEEF);
        v.note_on(f0, 0.85, &p, &mut rng);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            if Some(i) == off_at {
                v.note_off();
            }
            out.push(v.render(&p));
        }
        out
    }

    #[test]
    fn every_kind_is_audible_and_bounded() {
        for &k in ReedKind::ALL {
            for &f0 in &[55.0f32, 110.0, 220.0, 440.0, 1046.5, 2093.0] {
                for &sr in &[44100.0f32, 48000.0, 96000.0, 192_000.0] {
                    let buf = render(k, f0, sr, (sr * 0.5) as usize, None);
                    let peak = crate::peak(&buf);
                    assert!(
                        buf.iter().all(|x| x.is_finite()),
                        "{} @ {} Hz / {} Hz produced non-finite output",
                        k.name(),
                        f0,
                        sr
                    );
                    assert!(
                        peak > 0.02,
                        "{} @ {} Hz / {} Hz too quiet: {}",
                        k.name(),
                        f0,
                        sr,
                        peak
                    );
                    assert!(
                        peak <= 1.5,
                        "{} @ {} Hz / {} Hz too loud: {}",
                        k.name(),
                        f0,
                        sr,
                        peak
                    );
                }
            }
        }
    }

    #[test]
    fn extreme_pitches_stay_finite() {
        for &k in ReedKind::ALL {
            for &f0 in &[20.0f32, 8000.0, 12000.0, 0.0, -5.0] {
                let buf = render(k, f0, 44100.0, 8192, None);
                assert!(
                    buf.iter().all(|x| x.is_finite() && x.abs() <= 1.5),
                    "{} blew up at {} Hz",
                    k.name(),
                    f0
                );
            }
        }
    }

    #[test]
    fn goes_inactive_after_note_off() {
        let sr = 48000.0;
        for &k in ReedKind::ALL {
            let mut p = ReedParams::for_kind(k);
            p.level = 1.0;
            let mut v = ReedVoice::new(sr);
            let mut rng = Rng::new(7);
            v.note_on(220.0, 1.0, &p, &mut rng);
            for _ in 0..(sr * 0.2) as usize {
                v.render(&p);
            }
            assert!(v.is_active(), "{} never became active", k.name());
            v.note_off();
            let mut freed = 0usize;
            let limit = (sr * 4.0) as usize;
            while v.is_active() && freed < limit {
                v.render(&p);
                freed += 1;
            }
            assert!(
                !v.is_active(),
                "{} still active {} s after note_off",
                k.name(),
                freed as f32 / sr
            );
        }
    }

    #[test]
    fn held_organ_note_does_not_decay() {
        // A Hammond sustains dead flat; anything that fades is wrong.
        let sr = 48000.0;
        let buf = render(ReedKind::DrawbarOrgan, 220.0, sr, (sr * 2.0) as usize, None);
        let early = crate::rms(&buf[(sr * 0.3) as usize..(sr * 0.5) as usize]);
        let late = crate::rms(&buf[(sr * 1.7) as usize..(sr * 1.9) as usize]);
        assert!(early > 0.01 && late > 0.01, "organ silent: {early} {late}");
        // Rotary AM moves things around, so allow a generous window.
        assert!(
            late > early * 0.5 && late < early * 2.0,
            "held organ note is not flat: {early} -> {late}"
        );
    }

    #[test]
    fn note_on_clears_a_stolen_voice() {
        let sr = 48000.0;
        let mut p = ReedParams::for_kind(ReedKind::ChurchOrgan);
        let mut v = ReedVoice::new(sr);
        let mut rng = Rng::new(3);
        v.note_on(110.0, 1.0, &p, &mut rng);
        for _ in 0..4800 {
            v.render(&p);
        }
        // Steal into a silent registration; nothing should ring through.
        p.kind = ReedKind::DrawbarOrgan;
        p.drawbars = [0.0; 9];
        p.key_click = 0.0;
        p.breath = 0.0;
        v.note_on(440.0, 1.0, &p, &mut rng);
        let mut peak = 0.0f32;
        for _ in 0..4800 {
            peak = peak.max(v.render(&p).abs());
        }
        assert!(peak < 0.02, "stolen voice carried ringing over: {peak}");
    }

    #[test]
    fn velocity_changes_timbre_not_only_level() {
        // Harder playing must brighten a free reed, not just make it louder.
        let sr = 48000.0;
        let p = ReedParams::for_kind(ReedKind::Accordion);
        let centroid = |vel: f32| {
            let mut v = ReedVoice::new(sr);
            let mut rng = Rng::new(11);
            v.note_on(220.0, vel, &p, &mut rng);
            let mut buf = vec![0.0f32; 16384];
            for _ in 0..8192 {
                v.render(&p);
            }
            for s in buf.iter_mut() {
                *s = v.render(&p);
            }
            let mag = crate::fft::magnitude_spectrum(&buf);
            let (mut num, mut den) = (0.0f32, 1e-9f32);
            for (k, &m) in mag.iter().enumerate().skip(1) {
                num += k as f32 * m;
                den += m;
            }
            num / den
        };
        let soft = centroid(0.25);
        let hard = centroid(1.0);
        assert!(
            hard > soft * 1.15,
            "velocity did not brighten the reed: {soft} -> {hard}"
        );
    }

    #[test]
    fn musette_detune_produces_beating() {
        let sr = 48000.0;
        let peak_to_rms = |detune: f32| {
            let mut p = ReedParams::for_kind(ReedKind::Accordion);
            p.musette_detune = detune;
            p.vibrato = 0.0;
            let mut v = ReedVoice::new(sr);
            let mut rng = Rng::new(5);
            v.note_on(220.0, 0.8, &p, &mut rng);
            for _ in 0..(sr * 0.4) as usize {
                v.render(&p);
            }
            // Envelope of the last second: beating shows up as amplitude swing.
            let n = sr as usize;
            let mut env_min = f32::MAX;
            let mut env_max = 0.0f32;
            let mut acc = 0.0f32;
            for i in 0..n {
                acc = acc.max(v.render(&p).abs()) * 0.9995;
                if i > n / 4 {
                    env_min = env_min.min(acc);
                    env_max = env_max.max(acc);
                }
            }
            env_max / env_min.max(1e-6)
        };
        let straight = peak_to_rms(0.0);
        let musette = peak_to_rms(25.0);
        assert!(
            musette > straight * 1.1,
            "musette detune produced no beating: {straight} -> {musette}"
        );
    }

    #[test]
    fn pitch_is_correct() {
        // Some of these instruments legitimately put their loudest partial off
        // the fundamental — an accordion's 4' reed bank speaks the octave, a
        // bandoneon's third bank the sub-octave. So the test is that every
        // voice's strongest partial lands exactly on the played note's harmonic
        // grid, and that the fundamental itself is genuinely present.
        let sr = 48000.0;
        const N: usize = 16384;
        const GRID: [f32; 5] = [0.5, 1.0, 2.0, 3.0, 4.0];
        for &k in ReedKind::ALL {
            for &f0 in &[110.0f32, 220.0, 440.0] {
                let mut p = ReedParams::for_kind(k);
                // Isolate the tuning: no sub/quint drawbars, no detune, no
                // percussion tap, no rotary Doppler, no vibrato.
                p.drawbars = [0.0, 0.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
                p.musette_detune = 0.0;
                p.percussion_on = false;
                p.rotary_on = false;
                p.vibrato = 0.0;
                p.key_click = 0.0;
                let mut v = ReedVoice::new(sr);
                let mut rng = Rng::new(21);
                v.note_on(f0, 0.8, &p, &mut rng);
                for _ in 0..(sr * 0.4) as usize {
                    v.render(&p);
                }
                let mut buf = vec![0.0f32; N];
                for s in buf.iter_mut() {
                    *s = v.render(&p);
                }
                let bin = dominant_bin(&buf);
                let f = bin as f32 * sr / N as f32;
                let ratio = f / f0;
                let err = GRID
                    .iter()
                    .map(|g| (ratio - g).abs() / g)
                    .fold(f32::MAX, f32::min);
                assert!(
                    err < 0.03,
                    "{} @ {} Hz: dominant partial at {} Hz is off the harmonic grid \
                     (ratio {})",
                    k.name(),
                    f0,
                    f,
                    ratio
                );

                // The fundamental must actually be there, at the right bin.
                let mag = crate::fft::magnitude_spectrum(&buf);
                let peak = mag.iter().skip(1).fold(0.0f32, |m, &x| m.max(x));
                let fund = (f0 * N as f32 / sr).round() as usize;
                let here = mag[fund - 1].max(mag[fund]).max(mag[fund + 1]);
                assert!(
                    here > peak * 0.1,
                    "{} @ {} Hz: no energy at the fundamental ({} vs peak {})",
                    k.name(),
                    f0,
                    here,
                    peak
                );
            }
        }
    }

    #[test]
    fn key_click_adds_an_attack_transient() {
        let sr = 48000.0;
        let attack_peak = |click: f32| {
            let mut p = ReedParams::for_kind(ReedKind::DrawbarOrgan);
            p.key_click = click;
            p.rotary_on = false;
            let mut v = ReedVoice::new(sr);
            let mut rng = Rng::new(13);
            v.note_on(220.0, 1.0, &p, &mut rng);
            let mut hf = 0.0f32;
            let mut prev = 0.0f32;
            for _ in 0..240 {
                let s = v.render(&p);
                hf = hf.max((s - prev).abs());
                prev = s;
            }
            hf
        };
        assert!(
            attack_peak(1.0) > attack_peak(0.0) * 1.5,
            "key click is inaudible"
        );
    }

    #[test]
    fn no_click_on_release_when_the_kind_has_no_contacts() {
        // A bellows instrument has no key contacts, so releasing must not spit
        // a broadband transient.
        let sr = 48000.0;
        let p = ReedParams::for_kind(ReedKind::Accordion);
        assert_eq!(p.key_click, 0.0);
        let mut v = ReedVoice::new(sr);
        let mut rng = Rng::new(17);
        v.note_on(220.0, 0.9, &p, &mut rng);
        for _ in 0..(sr * 0.3) as usize {
            v.render(&p);
        }
        // Peak slew rate is the giveaway for a broadband transient.
        let mut prev = 0.0f32;
        let mut slew = |v: &mut ReedVoice, n: usize| {
            let mut m = 0.0f32;
            for _ in 0..n {
                let s = v.render(&p);
                m = m.max((s - prev).abs());
                prev = s;
            }
            m
        };
        let before = slew(&mut v, 256);
        v.note_off();
        let after = slew(&mut v, 256);
        assert!(
            after <= before * 1.25,
            "release produced a click: slew {before} -> {after}"
        );
    }

    #[test]
    fn adv_hostile_params() {
        let sr = 48000.0;
        let bad = [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            -1e30,
            1e30,
            -1.0,
        ];
        for &k in ReedKind::ALL {
            for &b in &bad {
                let mut p = ReedParams::for_kind(k);
                p.level = b;
                p.drawbars = [b; 9];
                p.percussion_decay = b;
                p.percussion_level = b;
                p.key_click = b;
                p.rotary_slow_hz = b;
                p.rotary_fast_hz = b;
                p.rotary_depth = b;
                p.musette_detune = b;
                p.breath = b;
                p.brightness = b;
                p.drive = b;
                p.vibrato = b;
                p.attack = b;
                p.release = b;
                let mut v = ReedVoice::new(sr);
                let mut rng = Rng::new(1);
                v.note_on(220.0, b, &p, &mut rng);
                for i in 0..8000 {
                    let s = v.render(&p);
                    assert!(
                        s.is_finite() && s.abs() <= 1.5,
                        "{} hostile {b} sample {i} = {s}",
                        k.name()
                    );
                }
            }
        }
    }

    #[test]
    fn adv_worst_case_level() {
        // Every drawbar out, percussion on, full drive, full level.
        for &k in ReedKind::ALL {
            for &sr in &[44100.0f32, 192_000.0] {
                for &f0 in &[20.0f32, 55.0, 220.0, 1000.0, 4000.0, 8000.0] {
                    let mut p = ReedParams::for_kind(k);
                    p.drawbars = [8.0; 9];
                    p.percussion_on = true;
                    p.percussion_level = 1.0;
                    p.drive = 1.0;
                    p.level = 2.0;
                    p.breath = 1.0;
                    p.brightness = 1.0;
                    p.key_click = 1.0;
                    p.rotary_depth = 1.0;
                    p.musette_detune = 60.0;
                    let mut v = ReedVoice::new(sr);
                    let mut rng = Rng::new(2);
                    v.note_on(f0, 1.0, &p, &mut rng);
                    let mut peak = 0.0f32;
                    for _ in 0..(sr * 1.5) as usize {
                        peak = peak.max(v.render(&p).abs());
                    }
                    assert!(
                        peak <= 1.5,
                        "{} @ {f0} Hz / {sr} Hz worst-case peak {peak}",
                        k.name()
                    );
                }
            }
        }
    }

    #[test]
    fn adv_long_release_frees() {
        let sr = 48000.0;
        for &k in ReedKind::ALL {
            let mut p = ReedParams::for_kind(k);
            p.release = 30.0;
            let mut v = ReedVoice::new(sr);
            let mut rng = Rng::new(4);
            v.note_on(220.0, 1.0, &p, &mut rng);
            for _ in 0..4800 {
                v.render(&p);
            }
            v.note_off();
            let mut n = 0usize;
            while v.is_active() && n < (sr * 60.0) as usize {
                v.render(&p);
                n += 1;
            }
            println!("{} freed after {} s", k.name(), n as f32 / sr);
            assert!(!v.is_active(), "{} leaked with a 30 s release", k.name());
        }
    }

    #[test]
    fn adv_one_bad_param_does_not_kill_the_note() {
        // A stray NaN from an automation curve or a preset randomiser used to
        // propagate into a phase increment and take the whole voice out.
        let sr = 48000.0;
        /// A named way of corrupting one parameter.
        type Poke = (&'static str, fn(&mut ReedParams));
        let poke: [Poke; 7] = [
            ("rotary_slow_hz", |p| p.rotary_slow_hz = f32::NAN),
            ("rotary_depth", |p| p.rotary_depth = f32::NAN),
            ("musette_detune", |p| p.musette_detune = f32::NAN),
            ("brightness", |p| p.brightness = f32::NAN),
            ("attack", |p| p.attack = f32::INFINITY),
            ("level", |p| p.level = f32::NAN),
            ("vibrato", |p| p.vibrato = f32::NAN),
        ];
        for &k in ReedKind::ALL {
            for (name, f) in poke.iter() {
                let mut p = ReedParams::for_kind(k);
                p.level = 1.0;
                f(&mut p);
                let mut v = ReedVoice::new(sr);
                let mut rng = Rng::new(19);
                v.note_on(220.0, 0.9, &p, &mut rng);
                let mut pk = 0.0f32;
                for _ in 0..24000 {
                    pk = pk.max(v.render(&p).abs());
                }
                assert!(
                    v.is_active() && pk > 0.02,
                    "{} lost the note to a bad `{name}` (peak {pk}, active {})",
                    k.name(),
                    v.is_active()
                );
            }
        }
    }

    #[test]
    fn adv_level_does_not_track_the_sample_rate() {
        // Partials muted for being above Nyquist must not make the survivors
        // louder, or the same patch changes level with the session rate.
        for &k in ReedKind::ALL {
            for &f0 in &[220.0f32, 2000.0] {
                let level = |sr: f32| {
                    let mut p = ReedParams::for_kind(k);
                    p.level = 1.0;
                    p.rotary_on = false;
                    p.vibrato = 0.0;
                    let mut v = ReedVoice::new(sr);
                    let mut rng = Rng::new(23);
                    v.note_on(f0, 0.85, &p, &mut rng);
                    for _ in 0..(sr * 0.3) as usize {
                        v.render(&p);
                    }
                    let mut buf = vec![0.0f32; (sr * 0.5) as usize];
                    for s in buf.iter_mut() {
                        *s = v.render(&p);
                    }
                    crate::rms(&buf)
                };
                let a = level(44100.0);
                let b = level(96000.0);
                assert!(
                    b > a * 0.75 && b < a * 1.33,
                    "{} @ {f0} Hz changes level with the rate: {a} -> {b}",
                    k.name()
                );
            }
        }
    }

    #[test]
    fn adv_sample_rate_switch_midnote() {
        for &k in ReedKind::ALL {
            let mut p = ReedParams::for_kind(k);
            p.level = 1.0;
            let mut v = ReedVoice::new(44100.0);
            let mut rng = Rng::new(6);
            v.note_on(110.0, 1.0, &p, &mut rng);
            for _ in 0..2000 {
                v.render(&p);
            }
            for &sr in &[8000.0f32, 384_000.0, 44100.0] {
                v.set_sample_rate(sr);
                v.note_on(110.0, 1.0, &p, &mut rng);
                for _ in 0..4000 {
                    let s = v.render(&p);
                    assert!(s.is_finite() && s.abs() <= 1.5, "{} @ {sr}: {s}", k.name());
                }
            }
        }
    }

    #[test]
    fn adv_perceived_pitch_is_the_played_note() {
        // A reed bank voiced at 16' must not out-shout the 8', or the
        // instrument quietly transposes itself down an octave. The tonewheel
        // organs are excluded on purpose: their 16' is a drawbar the player
        // pulled out, and 888 000 000 really is meant to sound that fat.
        let sr = 48000.0;
        const N: usize = 32768;
        for &k in ReedKind::ALL {
            if matches!(k, ReedKind::DrawbarOrgan | ReedKind::RockOrgan) {
                continue;
            }
            for &f0 in &[110.0f32, 220.0, 440.0] {
                let mut p = ReedParams::for_kind(k);
                p.vibrato = 0.0;
                p.rotary_on = false;
                let mut v = ReedVoice::new(sr);
                let mut rng = Rng::new(21);
                v.note_on(f0, 0.8, &p, &mut rng);
                for _ in 0..(sr * 0.5) as usize {
                    v.render(&p);
                }
                let mut buf = vec![0.0f32; N];
                for s in buf.iter_mut() {
                    *s = v.render(&p);
                }
                let mag = crate::fft::magnitude_spectrum(&buf);
                let band = |lo: f32, hi: f32| {
                    let a = ((lo * N as f32 / sr) as usize).max(1);
                    let b = ((hi * N as f32 / sr) as usize).min(mag.len() - 1);
                    mag[a..=b].iter().fold(0.0f32, |m, &x| m.max(x))
                };
                let fund = band(f0 * 0.97, f0 * 1.03);
                let sub = band(f0 * 0.485, f0 * 0.515);
                let oct = band(f0 * 1.94, f0 * 2.06);
                println!(
                    "{} @ {f0}: sub {sub:.4} fund {fund:.4} oct {oct:.4}",
                    k.name()
                );
                assert!(
                    fund > sub * 1.5,
                    "{} @ {f0}: sub-octave ({sub}) rivals the fundamental ({fund})",
                    k.name()
                );
                // An accordion's 4' bank legitimately makes the octave loud;
                // it just must not bury the note that was played.
                assert!(
                    fund > oct * 0.7,
                    "{} @ {f0}: octave ({oct}) swamps the fundamental ({fund})",
                    k.name()
                );
            }
        }
    }

    #[test]
    fn params_roundtrip_json() {
        for &k in ReedKind::ALL {
            let p = ReedParams::for_kind(k);
            let j = serde_json::to_string(&p).expect("serialize");
            let back: ReedParams = serde_json::from_str(&j).expect("deserialize");
            assert_eq!(back.kind, p.kind);
            assert_eq!(back.drawbars, p.drawbars);
        }
    }
}
