//! Signature instruments — this product's own family of haunted, atmospheric voices.
//!
//! Every other voice module in this crate models a real instrument. This one
//! does not: each [`SignatureKind`] is a *character*, built by pushing one of
//! the physical models (or a small purpose-built source) through the
//! [`crate::character_fx`] blocks until it stops sounding like the thing it
//! started as. The goal is a struck key that keeps singing after the strike, a
//! bell you hear arriving before it is hit, a music box whose mechanism is
//! dying — sounds with a story, not presets.
//!
//! # Architecture, and how to delete a kind you do not like
//!
//! The user is expected to audition these and cut the ones that do not earn
//! their place, so **every kind is independently removable**. There is no shared
//! state between kinds and no kind refers to another. The layout is:
//!
//! * [`SignatureVoice`] owns a *pool* of source voices and character blocks,
//!   each behind an `Option<Box<…>>` and each allocated on demand. Blocks are
//!   shared resources (like a mixer's aux bus), never shared state: every kind
//!   fully configures and resets the blocks it uses at `note_on`.
//! * Each kind gets exactly three things, all inside one clearly-marked
//!   `// === KIND: <Name> ===` block: an optional tiny state struct, a
//!   `on_<kind>` note-on function, and a `render_<kind>` per-sample function.
//!
//! To remove a kind: delete its enum variant, delete its entry in
//! [`SignatureKind::ALL`] / `name` / `description`, delete its `// === KIND:`
//! block, delete its state field from [`SignatureVoice`] (if it has one), and
//! delete its two `match` arms. Nothing else observes it — verified: no kind's
//! `on_`/`render_` pair touches any `st_*` field but its own.
//!
//! Two small level-compensation helpers, [`bank_noise_makeup`] and
//! [`pitch_comp`], are shared by the three [`ResonatorBank`] kinds (Pale
//! Hymnal, Oxide Bloom, Bowed Iron). They hold no state, so removing one of
//! those kinds needs nothing extra; removing all three leaves them unused and
//! the compiler will say so.
//!
//! # Realtime contract
//!
//! `render` never allocates, locks, prints or panics, and always ends in
//! `soft_clip`, which is a total function bounded to ±1 — so the documented
//! ±1.5 ceiling holds for *any* parameter set, velocity or sample rate, and a
//! non-finite value can never escape or persist. Per-kind trims are chosen so
//! the clipper is not doing musical work at sane settings; it is the last line
//! of defence, not the sound.
//!
//! Allocation happens in `new`, `set_sample_rate` and — for blocks a kind has
//! not needed before — in `note_on`. `note_on` is a control-thread-rate event,
//! not per-sample work, and a voice reaches its steady-state footprint after
//! one note per kind it plays. `render` is allocation-free unconditionally.
//!
//! Determinism, and its one limit. Every character block is seeded from a fixed
//! per-block salt and `reset()` at note-on, and the only per-note randomness
//! comes from the `Rng` handed to `note_on`, so **a fresh voice renders the same
//! audio from the same seed** — which is the guarantee the sample-pack exporter
//! needs, and which `renders_are_reproducible_from_a_seed` asserts bit for bit.
//!
//! A *reused* voice is a weaker guarantee: bit-identity, not audible character.
//! `ShimmerReverb::reset`, `TapeWowFlutter::reset` and `CombDrift::reset` in
//! [`crate::character_fx`] clear their delay lines and re-seed their `Drift`
//! walks but do not rewind their internal `SineLfo` phases, so a block that has
//! already run comes back with its modulators mid-cycle. No *energy* survives —
//! every delay line and filter state is cleared, which is what matters for voice
//! stealing, and `reused_voice_inherits_no_tail` asserts it — but the second
//! note's modulation is phase-shifted relative to a fresh one. Fixing that
//! properly means resetting those phases in `character_fx`; the kinds here
//! minimise the exposure by driving the movement from `Drift` (which does
//! rewind) wherever a block offers the choice.
//!
//! Voice lifetime: tails are long and evolving, but [`SignatureVoice::is_active`]
//! always goes false — on an energy threshold held for
//! [`SILENCE_HOLD_SECONDS`], and unconditionally within [`MAX_TAIL_SECONDS`] of
//! `note_off` via a click-free forced fade.

use crate::bowed::{BowedKind, BowedParams, BowedVoice};
use crate::character_fx::{
    clamp_out, saturate, soft_clip, AirBloom, BankTuning, CombDrift, Drift, GranularStutter,
    PitchShifter, ResonatorBank, ReverseSwell, ShimmerReverb, SpectralFreeze, TapeWowFlutter,
};
use crate::modal::{ModalKind, ModalParams, ModalVoice};
use crate::note::cents_to_ratio;
use crate::piano::{PianoKind, PianoParams, PianoVoice};
use crate::resonator::Biquad;
use crate::rng::Rng;
use crate::string_voice::{StringKind, StringParams, StringVoice};
use crate::vocal::{VocalKind, VocalParams, VocalVoice, Vowel};
use crate::wind::{WindKind, WindParams, WindVoice};

/// Hard ceiling on how long a voice may ring after `note_off`, in seconds.
/// Reaching it forces a 60 ms fade and retires the voice, so a shimmer tail set
/// to "infinite" can never hold a polyphonic slot forever.
pub const MAX_TAIL_SECONDS: f32 = 10.0;

/// Base seed for the character blocks. Per-block salts are XORed in so two
/// blocks inside one voice never share a random sequence.
const SEED: u64 = 0x5369_676E_4861_766F;

// ---------------------------------------------------------------------------
// Kinds
// ---------------------------------------------------------------------------

/// The signature instruments. Each is a distinct character, not a variation.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SignatureKind {
    /// Struck key blooming into a detuned singing chord-cloud.
    #[default]
    PaleHymnal,
    /// Bell heard mostly through its own reversed approach.
    Augury,
    /// Glassy bowed texture climbing forever.
    Glasswake,
    /// Music box with a dying transport.
    WoundMechanism,
    /// Choir through a wall.
    NextRoom,
    /// Corroded metal excited by noise instead of a mallet.
    OxideBloom,
    /// Breathing sub with slow filter and pitch drift.
    Leviathan,
    /// Bell shattered into granular debris.
    Shatterpeal,
    /// Fragile high tremor that decays into air.
    Filament,
    /// Organ swelling backwards into a cathedral.
    NaveInhale,
    /// Plucked string played underwater.
    DrownedLyre,
    /// Rhythmic, unstable stuttered grains.
    Loom,
    /// A breath captured and suspended.
    HeldBreath,
    /// Sustained metallic friction — bowed, not struck.
    BowedIron,
    /// One note splitting into two ghosts that drift apart.
    Parallax,
    /// A struck resonance whose reverb sinks instead of rising.
    Undertow,
}

impl SignatureKind {
    /// Every variant, in browser order.
    pub const ALL: &'static [SignatureKind] = &[
        SignatureKind::PaleHymnal,
        SignatureKind::Augury,
        SignatureKind::Glasswake,
        SignatureKind::WoundMechanism,
        SignatureKind::NextRoom,
        SignatureKind::OxideBloom,
        SignatureKind::Leviathan,
        SignatureKind::Shatterpeal,
        SignatureKind::Filament,
        SignatureKind::NaveInhale,
        SignatureKind::DrownedLyre,
        SignatureKind::Loom,
        SignatureKind::HeldBreath,
        SignatureKind::BowedIron,
        SignatureKind::Parallax,
        SignatureKind::Undertow,
    ];

    /// Display name.
    pub fn name(&self) -> &'static str {
        match self {
            SignatureKind::PaleHymnal => "Pale Hymnal",
            SignatureKind::Augury => "Augury",
            SignatureKind::Glasswake => "Glasswake",
            SignatureKind::WoundMechanism => "Wound Mechanism",
            SignatureKind::NextRoom => "The Next Room",
            SignatureKind::OxideBloom => "Oxide Bloom",
            SignatureKind::Leviathan => "Leviathan",
            SignatureKind::Shatterpeal => "Shatterpeal",
            SignatureKind::Filament => "Filament",
            SignatureKind::NaveInhale => "Nave Inhale",
            SignatureKind::DrownedLyre => "Drowned Lyre",
            SignatureKind::Loom => "Loom",
            SignatureKind::HeldBreath => "Held Breath",
            SignatureKind::BowedIron => "Bowed Iron",
            SignatureKind::Parallax => "Parallax",
            SignatureKind::Undertow => "Undertow",
        }
    }

    /// One-sentence character description for the preset browser.
    pub fn description(&self) -> &'static str {
        match self {
            SignatureKind::PaleHymnal => {
                "A felt-soft key that blooms into a slowly detuning chord of sympathetic strings."
            }
            SignatureKind::Augury => {
                "A bell that arrives backwards first and is only struck once the swell has landed."
            }
            SignatureKind::Glasswake => {
                "A glassy bowed drone whose reverb keeps climbing an octave at a time."
            }
            SignatureKind::WoundMechanism => {
                "A music box with a failing transport: wow, flutter, dropouts and cylinder ticks."
            }
            SignatureKind::NextRoom => {
                "A choir on the other side of a wall - the vowels survive, the words do not."
            }
            SignatureKind::OxideBloom => {
                "Corroded metal excited by a burst of noise instead of a mallet."
            }
            SignatureKind::Leviathan => {
                "A vast sub that breathes, drifting in pitch and cutoff like something asleep."
            }
            SignatureKind::Shatterpeal => {
                "A church bell shattered into granular debris that reassembles itself."
            }
            SignatureKind::Filament => {
                "A thin, trembling high tone that burns down and decays into pure air."
            }
            SignatureKind::NaveInhale => {
                "An organ that swells backwards, inhaling itself into a vast dark nave."
            }
            SignatureKind::DrownedLyre => {
                "A harp plucked underwater - dark, wavering and slowly going out of tune."
            }
            SignatureKind::Loom => {
                "A stuttering rhythmic weave of frozen grains that never repeats the same bar."
            }
            SignatureKind::HeldBreath => {
                "A bamboo flute breath captured mid-phrase and suspended indefinitely."
            }
            SignatureKind::BowedIron => {
                "Sustained metallic friction: a slab of iron bowed rather than struck."
            }
            SignatureKind::Parallax => {
                "One struck note that splits into two ghosts drifting slowly apart in pitch."
            }
            SignatureKind::Undertow => {
                "A warm struck resonance whose reverb sinks an octave at a time instead of rising."
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Parameters
// ---------------------------------------------------------------------------

/// Player-facing controls. Deliberately a small set of *character* macros
/// rather than one knob per internal block: each kind maps them onto whatever
/// it is actually made of, and the mapping is documented in that kind's block.
/// All fields are 0..1 except `level`.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SignatureParams {
    pub kind: SignatureKind,
    /// Sympathetic / resonant bloom: how much of the sound is ringing bodies
    /// rather than the source itself.
    pub resonance: f32,
    /// Amount of pitch-shifted (rising or, for `Undertow`, falling) reverb.
    pub shimmer: f32,
    /// Size and length of the surrounding space.
    pub space: f32,
    /// Tuning and transport instability - detune spread, wow, wander.
    pub drift: f32,
    /// Granular fracture: grain length and how broken the source becomes.
    pub grain: f32,
    /// Dark to bright, everywhere it makes sense (filters, hammer hardness,
    /// bow position, damping).
    pub tone: f32,
    /// Tail length multiplier for the source's own decay.
    pub decay: f32,
    /// Breath / noise content.
    pub air: f32,
    /// Rate of movement: LFOs, grain density, tremor, rhythm.
    pub motion: f32,
    /// Onset softness; also the pre-roll length of the reverse-swell kinds.
    pub attack: f32,
    /// Output level, 0..2.
    pub level: f32,
}

impl Default for SignatureParams {
    fn default() -> Self {
        SignatureParams {
            kind: SignatureKind::PaleHymnal,
            resonance: 0.5,
            shimmer: 0.5,
            space: 0.5,
            drift: 0.5,
            grain: 0.5,
            tone: 0.5,
            decay: 0.5,
            air: 0.5,
            motion: 0.5,
            attack: 0.5,
            level: 1.0,
        }
    }
}

/// Clamp a macro control to 0..1, mapping non-finite input to the midpoint.
#[inline]
fn m(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

// ---------------------------------------------------------------------------
// Small shared primitives
// ---------------------------------------------------------------------------

/// Parabolic sine for `phase` in 0..1 (peak error ≈0.1%). Cheap enough to run
/// eight partials per voice without a wavetable or a `sin` call.
#[inline]
fn psin(phase: f32) -> f32 {
    let t = phase - phase.floor();
    let v = 2.0 * t - 1.0;
    let y = 4.0 * v * (1.0 - v.abs());
    -(0.775 * y + 0.225 * y * y.abs())
}

const PARTIALS: usize = 8;

/// A tiny additive oscillator bank — the source for the kinds that are not
/// built on one of the physical models. Partials at or above 0.45·Nyquist are
/// muted rather than aliased down.
#[derive(Clone, Copy)]
struct Additive {
    phase: [f32; PARTIALS],
    inc: [f32; PARTIALS],
    amp: [f32; PARTIALS],
}

impl Additive {
    fn new() -> Self {
        Additive {
            phase: [0.0; PARTIALS],
            inc: [0.0; PARTIALS],
            amp: [0.0; PARTIALS],
        }
    }

    fn clear(&mut self) {
        self.phase = [0.0; PARTIALS];
        self.inc = [0.0; PARTIALS];
        self.amp = [0.0; PARTIALS];
    }

    fn set(&mut self, i: usize, freq: f32, amp: f32, sample_rate: f32) {
        if i >= PARTIALS {
            return;
        }
        let sr = sample_rate.max(1.0);
        let ok = freq.is_finite() && amp.is_finite() && freq > 1.0 && freq < sr * 0.45;
        self.inc[i] = if ok { freq / sr } else { 0.0 };
        self.amp[i] = if ok { amp } else { 0.0 };
        // Spread the start phases so the sum does not begin as one big impulse.
        self.phase[i] = i as f32 * 0.137;
    }

    /// Advance and sum. `ratio` transposes every partial together.
    #[inline]
    fn process(&mut self, ratio: f32) -> f32 {
        let r = if ratio.is_finite() {
            ratio.clamp(0.25, 4.0)
        } else {
            1.0
        };
        let mut s = 0.0f32;
        for i in 0..PARTIALS {
            if self.amp[i] == 0.0 {
                continue;
            }
            s += psin(self.phase[i]) * self.amp[i];
            self.phase[i] += self.inc[i] * r;
            if self.phase[i] >= 1.0 {
                self.phase[i] -= self.phase[i].floor();
            }
        }
        s
    }
}

/// Gate-driven exponential attack/release envelope for the custom sources.
#[derive(Clone, Copy, Default)]
struct ArEnv {
    level: f32,
    atk: f32,
    rel: f32,
    gate: bool,
}

impl ArEnv {
    fn set(&mut self, attack_s: f32, release_s: f32, sample_rate: f32) {
        let sr = sample_rate.max(1.0);
        self.atk = (1.0 / (attack_s.clamp(0.002, 20.0) * sr)).clamp(1e-7, 1.0);
        self.rel = (1.0 / (release_s.clamp(0.002, 30.0) * sr)).clamp(1e-7, 1.0);
    }
    fn reset(&mut self) {
        self.level = 0.0;
        self.gate = false;
    }
    #[inline]
    fn process(&mut self) -> f32 {
        let (target, c) = if self.gate {
            (1.0, self.atk)
        } else {
            (0.0, self.rel)
        };
        self.level += (target - self.level) * c;
        self.level.clamp(0.0, 1.0)
    }
}

// ---------------------------------------------------------------------------
// Per-kind state structs
//
// Each belongs to exactly one kind and is named after it. They live here rather
// than inline so `SignatureVoice`'s field list stays readable; deleting a kind
// means deleting its struct here, its field below, and its `// === KIND:` block.
// ---------------------------------------------------------------------------

/// [`SignatureKind::PaleHymnal`]: how loud the sympathetic cloud sits behind
/// the hammer, and how hard the hammer drives it.
#[derive(Clone, Copy, Default)]
struct HymnalState {
    cloud: f32,
    drive: f32,
}

/// [`SignatureKind::Augury`]: when to land the real strike, and how loud the
/// pre-roll ghost that feeds the reversal is.
#[derive(Clone, Copy, Default)]
struct AuguryState {
    strike_at: u64,
    struck: bool,
    ghost: f32,
}

/// [`SignatureKind::WoundMechanism`]: dropout scheduler and cylinder tick.
#[derive(Clone, Copy, Default)]
struct MechState {
    gain: f32,
    smooth: f32,
    drop_left: u64,
    next_drop: u64,
    drop_len: u64,
    gap: u64,
    tick_phase: f32,
    tick_inc: f32,
    tick_env: f32,
    tick_coef: f32,
    tick_amp: f32,
}

/// [`SignatureKind::OxideBloom`]: the noise strike envelope and the scraping
/// wind that keeps the metal alive while the key is held.
#[derive(Clone, Copy, Default)]
struct OxideState {
    burst: f32,
    coef: f32,
    wind: f32,
    makeup: f32,
}

/// Sample rate the per-kind reference gains `k` are defined at.
const BANK_SR_REF: f32 = 44_100.0;

/// Makeup gain for a noise-driven [`ResonatorBank`].
///
/// The bank normalises its drive by `(1 - pole radius)`, so a noise-excited
/// bank's steady level falls as `1/sqrt(T60)`. It does **not** fall with the
/// sample rate: measured over 44.1/48/96/192 kHz with the makeup divided back
/// out, the bank's own steady output *rises* as roughly `sqrt(sample_rate)`
/// (a higher rate fits more modes under Nyquist and each mode's analogue
/// bandwidth is a smaller share of the noise's total power). Compensating in
/// the same direction instead of the opposite one made Bowed Iron 12 dB louder
/// at 192 kHz than at 44.1 kHz and drove it deep into the output clipper, so
/// the sample-rate term is normalised to [`BANK_SR_REF`] and inverted.
///
/// `k` is the per-kind reference gain, defined at [`BANK_SR_REF`]; the value at
/// 44.1 kHz is therefore unchanged by this correction.
fn bank_noise_makeup(t60: f32, sample_rate: f32, k: f32) -> f32 {
    let sr = sample_rate.max(1.0);
    let x = (t60.max(0.05) * BANK_SR_REF / 6.9078).max(1.0);
    (x.sqrt() * k * (BANK_SR_REF / sr).sqrt()).clamp(0.1, 400.0)
}

/// Level compensation for a resonator bank's root pitch. A low root fits more
/// modes below Nyquist and each one carries more energy, so a bank tracking the
/// keyboard would get quieter as you play up. `exponent` is fitted per kind.
fn pitch_comp(root_hz: f32, exponent: f32) -> f32 {
    let r = if root_hz.is_finite() {
        (root_hz / 220.0).clamp(0.05, 20.0)
    } else {
        1.0
    };
    r.powf(exponent).clamp(0.1, 8.0)
}

/// [`SignatureKind::Leviathan`]: drift depths and the filter's rest cutoff.
#[derive(Clone, Copy, Default)]
struct SubState {
    cutoff: f32,
    q: f32,
    pitch_depth: f32,
    sat: f32,
}

/// [`SignatureKind::Filament`]: depth of the tremor's pitch component.
#[derive(Clone, Copy, Default)]
struct FilamentState {
    pitch_depth: f32,
}

/// [`SignatureKind::NaveInhale`]: pitch wander depth and how much of the
/// backwards layer is folded back in.
#[derive(Clone, Copy, Default)]
struct NaveState {
    pitch_depth: f32,
    reverse: f32,
    /// Tremulant: the wind-wobble valve every pipe organ has, and the single
    /// cue that says "organ" before the reverb has even started.
    trem_phase: f32,
    trem_inc: f32,
    trem_depth: f32,
}

/// [`SignatureKind::Loom`]: the step clock and the current grain gate.
#[derive(Clone, Copy, Default)]
struct LoomState {
    phase: f32,
    inc: f32,
    gate: f32,
    coef: f32,
    freeze_at: u64,
    frozen: bool,
    hit_p: f32,
}

/// [`SignatureKind::HeldBreath`]: when to capture, and the live source fade.
#[derive(Clone, Copy, Default)]
struct HeldState {
    freeze_at: u64,
    frozen: bool,
    src: f32,
    fade: f32,
}

/// [`SignatureKind::BowedIron`]: bow pressure shaping.
#[derive(Clone, Copy, Default)]
struct IronState {
    force: f32,
    makeup: f32,
}

/// [`SignatureKind::Parallax`]: the separation ramp between the two ghosts and
/// how loud they are against the original.
#[derive(Clone, Copy, Default)]
struct SplitState {
    t: f32,
    inc: f32,
    cents: f32,
    ghost: f32,
}

/// [`SignatureKind::Undertow`]: how fast the tail sinks into the dark.
#[derive(Clone, Copy, Default)]
struct UndertowState {
    inc: f32,
    t: f32,
    top: f32,
}

// ---------------------------------------------------------------------------
// Voice
// ---------------------------------------------------------------------------

/// One polyphonic signature voice.
///
/// Sources and character blocks are allocated the first time a kind needs them
/// and kept afterwards, so a voice that only ever plays one kind pays for one
/// kind. `render` is allocation-free in all cases.
pub struct SignatureVoice {
    sample_rate: f32,
    kind: SignatureKind,
    rng: Rng,

    // --- source voices (shared pool, one per model) ---
    piano: Option<Box<PianoVoice>>,
    modal: Option<Box<ModalVoice>>,
    string: Option<Box<StringVoice>>,
    bowed: Option<Box<BowedVoice>>,
    vocal: Option<Box<VocalVoice>>,
    wind: Option<Box<WindVoice>>,
    piano_p: PianoParams,
    modal_p: ModalParams,
    string_p: StringParams,
    bowed_p: BowedParams,
    vocal_p: VocalParams,
    wind_p: WindParams,

    // --- character blocks (shared pool) ---
    verb: Option<Box<ShimmerReverb>>,
    bank: Option<Box<ResonatorBank>>,
    grain: Option<Box<GranularStutter>>,
    freeze: Option<Box<SpectralFreeze>>,
    swell: Option<Box<ReverseSwell>>,
    tape: Option<Box<TapeWowFlutter>>,
    comb: Option<Box<CombDrift>>,
    air: Option<Box<AirBloom>>,
    shift_a: Option<Box<PitchShifter>>,
    shift_b: Option<Box<PitchShifter>>,

    // --- generic scratch, reconfigured from scratch by whichever kind is
    //     playing; never carries meaning between kinds ---
    lp: Biquad,
    bp: Biquad,
    hp: Biquad,
    drift_a: Drift,
    drift_b: Drift,
    osc: Additive,
    /// Pitch multiplier from the wheel. 1.0 is unbent.
    ///
    /// ⚠ **Forwarded, not re-implemented.** A Signature kind is a composition
    /// of the other modelled engines plus an additive bank, and every one of
    /// those already knows how to bend itself. Bending the composite any other
    /// way would be a fourteenth pitch path disagreeing with thirteen.
    bend: f32,
    env: ArEnv,
    ctl: u32,

    // --- per-kind state (see the matching `// === KIND:` block) ---
    st_hymnal: HymnalState,
    st_augury: AuguryState,
    st_mech: MechState,
    st_oxide: OxideState,
    st_sub: SubState,
    st_filament: FilamentState,
    st_nave: NaveState,
    st_loom: LoomState,
    st_held: HeldState,
    st_iron: IronState,
    st_split: SplitState,
    st_undertow: UndertowState,

    // --- lifecycle ---
    freq: f32,
    vel: f32,
    gate: bool,
    active: bool,
    age: u64,
    min_age: u64,
    off_age: u64,
    tail_limit: u64,
    fade: f32,
    fade_step: f32,
    follow: f32,
    follow_coef: f32,
    silent: u64,
    silent_needed: u64,
}

/// Retire threshold on the smoothed output magnitude. Roughly -90 dBFS.
const SILENCE: f32 = 3.0e-5;

/// How long the follower has to stay under [`SILENCE`] before the voice is
/// retired. Retiring on a single sample is wrong for this family: several kinds
/// are *gaps* between events (Loom's step clock can miss enough steps in a row
/// to empty the granulator, Wound Mechanism's transport drops out, Augury is
/// near-silent through its whole pre-roll), and a voice that retires inside a
/// gap is dead for good - `render` returns 0.0 from then on, so the rest of a
/// held note is lost. A quarter of a second of continuous silence is well
/// beyond any of those gaps and still frees the slot promptly.
const SILENCE_HOLD_SECONDS: f32 = 0.25;

impl SignatureVoice {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sanitize_sr(sample_rate);
        let mut v = SignatureVoice {
            sample_rate: sr,
            kind: SignatureKind::default(),
            rng: Rng::new(SEED),
            piano: None,
            modal: None,
            string: None,
            bowed: None,
            vocal: None,
            wind: None,
            piano_p: PianoParams::default(),
            modal_p: ModalParams::default(),
            string_p: StringParams::default(),
            bowed_p: BowedParams::default(),
            vocal_p: VocalParams::default(),
            wind_p: WindParams::default(),
            verb: None,
            bank: None,
            grain: None,
            freeze: None,
            swell: None,
            tape: None,
            comb: None,
            air: None,
            shift_a: None,
            shift_b: None,
            lp: Biquad::default(),
            bp: Biquad::default(),
            hp: Biquad::default(),
            drift_a: Drift::new(0.2, sr, SEED ^ 0x0D01),
            drift_b: Drift::new(0.13, sr, SEED ^ 0x0D02),
            osc: Additive::new(),
            bend: 1.0,
            env: ArEnv::default(),
            ctl: 0,
            st_hymnal: HymnalState::default(),
            st_augury: AuguryState::default(),
            st_mech: MechState::default(),
            st_oxide: OxideState::default(),
            st_sub: SubState::default(),
            st_filament: FilamentState::default(),
            st_nave: NaveState::default(),
            st_loom: LoomState::default(),
            st_held: HeldState::default(),
            st_iron: IronState::default(),
            st_split: SplitState::default(),
            st_undertow: UndertowState::default(),
            freq: 220.0,
            vel: 0.8,
            gate: false,
            active: false,
            age: 0,
            min_age: 0,
            off_age: u64::MAX,
            tail_limit: 0,
            fade: 1.0,
            fade_step: 0.0,
            follow: 0.0,
            follow_coef: 0.0,
            silent: 0,
            silent_needed: 0,
        };
        v.recompute_timing();
        v
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sanitize_sr(sr);
        if (sr - self.sample_rate).abs() < 0.5 {
            return;
        }
        self.sample_rate = sr;
        // Every allocated block reallocates its own buffers here; nothing is
        // dropped, so a later note_on on the same kind allocates nothing.
        if let Some(v) = self.piano.as_mut() {
            v.set_sample_rate(sr);
        }
        if let Some(v) = self.modal.as_mut() {
            v.set_sample_rate(sr);
        }
        if let Some(v) = self.string.as_mut() {
            v.set_sample_rate(sr);
        }
        if let Some(v) = self.bowed.as_mut() {
            v.set_sample_rate(sr);
        }
        if let Some(v) = self.vocal.as_mut() {
            v.set_sample_rate(sr);
        }
        if let Some(v) = self.wind.as_mut() {
            v.set_sample_rate(sr);
        }
        if let Some(b) = self.verb.as_mut() {
            b.set_sample_rate(sr);
        }
        if let Some(b) = self.bank.as_mut() {
            b.set_sample_rate(sr);
        }
        if let Some(b) = self.grain.as_mut() {
            b.set_sample_rate(sr);
        }
        if let Some(b) = self.freeze.as_mut() {
            b.set_sample_rate(sr);
        }
        if let Some(b) = self.swell.as_mut() {
            b.set_sample_rate(sr);
        }
        if let Some(b) = self.tape.as_mut() {
            b.set_sample_rate(sr);
        }
        if let Some(b) = self.comb.as_mut() {
            b.set_sample_rate(sr);
        }
        if let Some(b) = self.air.as_mut() {
            b.set_sample_rate(sr);
        }
        if let Some(b) = self.shift_a.as_mut() {
            b.set_sample_rate(sr);
        }
        if let Some(b) = self.shift_b.as_mut() {
            b.set_sample_rate(sr);
        }
        self.drift_a.set_sample_rate(sr);
        self.drift_b.set_sample_rate(sr);
        self.recompute_timing();
        self.reset();
    }

    fn recompute_timing(&mut self) {
        let sr = self.sample_rate;
        self.tail_limit = (MAX_TAIL_SECONDS * sr) as u64;
        self.fade_step = 1.0 / (0.06 * sr);
        // ~120 ms smoothing on the retirement follower.
        self.follow_coef = (-1.0 / (0.12 * sr)).exp();
        self.silent_needed = (SILENCE_HOLD_SECONDS * sr) as u64;
    }

    pub fn reset(&mut self) {
        self.gate = false;
        self.active = false;
        self.age = 0;
        self.off_age = u64::MAX;
        self.fade = 1.0;
        self.follow = 0.0;
        self.silent = 0;
        self.ctl = 0;
        self.lp.reset();
        self.bp.reset();
        self.hp.reset();
        self.drift_a.reset();
        self.drift_b.reset();
        self.osc.clear();
        self.env.reset();
        if let Some(v) = self.piano.as_mut() {
            v.reset();
        }
        if let Some(v) = self.modal.as_mut() {
            v.reset();
        }
        if let Some(v) = self.string.as_mut() {
            v.reset();
        }
        if let Some(v) = self.bowed.as_mut() {
            v.reset();
        }
        if let Some(v) = self.vocal.as_mut() {
            v.reset();
        }
        if let Some(v) = self.wind.as_mut() {
            v.reset();
        }
        if let Some(b) = self.verb.as_mut() {
            b.reset();
        }
        if let Some(b) = self.bank.as_mut() {
            b.reset();
        }
        if let Some(b) = self.grain.as_mut() {
            b.reset();
        }
        if let Some(b) = self.freeze.as_mut() {
            b.reset();
        }
        if let Some(b) = self.swell.as_mut() {
            b.reset();
        }
        if let Some(b) = self.tape.as_mut() {
            b.reset();
        }
        if let Some(b) = self.comb.as_mut() {
            b.reset();
        }
        if let Some(b) = self.air.as_mut() {
            b.reset();
        }
        if let Some(b) = self.shift_a.as_mut() {
            b.reset();
        }
        if let Some(b) = self.shift_b.as_mut() {
            b.reset();
        }
        self.st_hymnal = HymnalState::default();
        self.st_augury = AuguryState::default();
        self.st_mech = MechState::default();
        self.st_oxide = OxideState::default();
        self.st_sub = SubState::default();
        self.st_filament = FilamentState::default();
        self.st_nave = NaveState::default();
        self.st_loom = LoomState::default();
        self.st_held = HeldState::default();
        self.st_iron = IronState::default();
        self.st_split = SplitState::default();
        self.st_undertow = UndertowState::default();
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn note_on(&mut self, freq_hz: f32, velocity: f32, p: &SignatureParams, rng: &mut Rng) {
        let sr = self.sample_rate;
        // ⚠ Struck unbent; `Voice::render` re-applies the live wheel on the
        // first sample, so the bend is expressed in exactly one place.
        self.bend = 1.0;
        self.freq = if freq_hz.is_finite() {
            freq_hz.clamp(20.0, 8000.0)
        } else {
            220.0
        };
        self.vel = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            0.8
        };
        // One draw from the caller's stream seeds everything per-note random,
        // so a seeded render is reproducible sample for sample.
        let note_seed = rng.next_u64();
        self.reset();
        self.rng = Rng::new(note_seed ^ SEED);
        self.kind = p.kind;
        self.min_age = (0.5 * sr) as u64;

        match p.kind {
            SignatureKind::PaleHymnal => self.on_pale_hymnal(p),
            SignatureKind::Augury => self.on_augury(p),
            SignatureKind::Glasswake => self.on_glasswake(p),
            SignatureKind::WoundMechanism => self.on_wound_mechanism(p),
            SignatureKind::NextRoom => self.on_next_room(p),
            SignatureKind::OxideBloom => self.on_oxide_bloom(p),
            SignatureKind::Leviathan => self.on_leviathan(p),
            SignatureKind::Shatterpeal => self.on_shatterpeal(p),
            SignatureKind::Filament => self.on_filament(p),
            SignatureKind::NaveInhale => self.on_nave_inhale(p),
            SignatureKind::DrownedLyre => self.on_drowned_lyre(p),
            SignatureKind::Loom => self.on_loom(p),
            SignatureKind::HeldBreath => self.on_held_breath(p),
            SignatureKind::BowedIron => self.on_bowed_iron(p),
            SignatureKind::Parallax => self.on_parallax(p),
            SignatureKind::Undertow => self.on_undertow(p),
        }

        self.gate = true;
        self.env.gate = true;
        self.active = true;
        self.age = 0;
        self.off_age = u64::MAX;
        self.fade = 1.0;
        self.follow = 1.0;
    }

    /// ⛔⛔ **BUILD EVERY BLOCK THIS KIND NEEDS, WITHOUT SOUNDING.**
    ///
    /// ▶ The `need_*` helpers are `get_or_insert_with`, so a kind's source
    /// voices and character blocks are built **the first time a note asks for
    /// them** — which, in a DAW, is on the audio thread. Ronin measured it:
    /// the ninth simultaneous note on the Signature engine allocated twenty
    /// times in the render callback, because voices 8..15 had never been used.
    ///
    /// ⚠ Call this off the audio thread — Ronin does, from `Crucible`'s
    /// `set_param`, which runs while the graph is being built.
    ///
    /// ⚠ It runs the kind's own set-up and then leaves the voice **silent and
    /// inactive**: `render` answers 0.0 while `active` is false, so a primed
    /// voice is indistinguishable from a fresh one until it is struck.
    pub fn prime(&mut self, p: &SignatureParams) {
        self.kind = p.kind;
        match p.kind {
            SignatureKind::PaleHymnal => self.on_pale_hymnal(p),
            SignatureKind::Augury => self.on_augury(p),
            SignatureKind::Glasswake => self.on_glasswake(p),
            SignatureKind::WoundMechanism => self.on_wound_mechanism(p),
            SignatureKind::NextRoom => self.on_next_room(p),
            SignatureKind::OxideBloom => self.on_oxide_bloom(p),
            SignatureKind::Leviathan => self.on_leviathan(p),
            SignatureKind::Shatterpeal => self.on_shatterpeal(p),
            SignatureKind::Filament => self.on_filament(p),
            SignatureKind::NaveInhale => self.on_nave_inhale(p),
            SignatureKind::DrownedLyre => self.on_drowned_lyre(p),
            SignatureKind::Loom => self.on_loom(p),
            SignatureKind::HeldBreath => self.on_held_breath(p),
            SignatureKind::BowedIron => self.on_bowed_iron(p),
            SignatureKind::Parallax => self.on_parallax(p),
            SignatureKind::Undertow => self.on_undertow(p),
        }
        self.gate = false;
        self.env.gate = false;
        self.active = false;
    }

    /// Bend every source this kind is built from to `ratio` x its pitch.
    ///
    /// ⚠ **The character blocks are deliberately untouched, with ONE
    /// exception.** A reverb, a tape wow, a spectral freeze and a pitch
    /// shifter are the *room and the medium*, and bending those with the note
    /// is what a varispeed does to a whole mix. The **resonator bank** is not
    /// one of those: it is tuned by `set_root` to the played note and on the
    /// kinds built around it — Pale Hymnal's sympathetic cloud is the loudest
    /// and longest part of the sound — it *is* the instrument. Left behind, it
    /// detunes against the source it is supposed to be ringing with. Measured
    /// before that was fixed: a fifth of bend moved this kind by x1.000.
    pub fn set_bend(&mut self, ratio: f32) {
        if !ratio.is_finite() || ratio <= 0.0 {
            return;
        }
        self.bend = ratio;
        if let Some(v) = self.piano.as_mut() {
            v.set_bend(ratio);
        }
        if let Some(v) = self.modal.as_mut() {
            v.set_bend(ratio);
        }
        if let Some(v) = self.string.as_mut() {
            v.set_bend(ratio);
        }
        if let Some(v) = self.bowed.as_mut() {
            v.set_bend(ratio);
        }
        if let Some(v) = self.vocal.as_mut() {
            v.set_bend(ratio);
        }
        if let Some(v) = self.wind.as_mut() {
            v.set_bend(ratio);
        }
        if let Some(b) = self.bank.as_mut() {
            b.set_bend(ratio);
        }
    }

    pub fn note_off(&mut self) {
        if !self.active || !self.gate {
            return;
        }
        self.gate = false;
        self.env.gate = false;
        self.off_age = self.age;
        if let Some(v) = self.piano.as_mut() {
            v.note_off();
        }
        if let Some(v) = self.modal.as_mut() {
            v.note_off();
        }
        if let Some(v) = self.string.as_mut() {
            v.note_off();
        }
        if let Some(v) = self.bowed.as_mut() {
            v.note_off();
        }
        if let Some(v) = self.vocal.as_mut() {
            v.note_off();
        }
        if let Some(v) = self.wind.as_mut() {
            v.note_off();
        }
        // The freeze layer is the one block that would otherwise hold forever.
        if let Some(b) = self.freeze.as_mut() {
            b.release();
        }
    }

    /// Mono output, bounded to ±1 by construction (the closing `soft_clip` is a
    /// total function), and therefore inside the crate-wide ±1.5 contract.
    #[inline]
    pub fn render(&mut self, p: &SignatureParams) -> f32 {
        if !self.active {
            return 0.0;
        }
        let x = match self.kind {
            SignatureKind::PaleHymnal => self.render_pale_hymnal(p),
            SignatureKind::Augury => self.render_augury(p),
            SignatureKind::Glasswake => self.render_glasswake(p),
            SignatureKind::WoundMechanism => self.render_wound_mechanism(p),
            SignatureKind::NextRoom => self.render_next_room(p),
            SignatureKind::OxideBloom => self.render_oxide_bloom(p),
            SignatureKind::Leviathan => self.render_leviathan(p),
            SignatureKind::Shatterpeal => self.render_shatterpeal(p),
            SignatureKind::Filament => self.render_filament(p),
            SignatureKind::NaveInhale => self.render_nave_inhale(p),
            SignatureKind::DrownedLyre => self.render_drowned_lyre(p),
            SignatureKind::Loom => self.render_loom(p),
            SignatureKind::HeldBreath => self.render_held_breath(p),
            SignatureKind::BowedIron => self.render_bowed_iron(p),
            SignatureKind::Parallax => self.render_parallax(p),
            SignatureKind::Undertow => self.render_undertow(p),
        };
        let x = if x.is_finite() { x } else { 0.0 };

        self.ctl = (self.ctl + 1) & 63;
        self.age = self.age.saturating_add(1);

        // Hard tail cap: once a released voice has rung for MAX_TAIL_SECONDS it
        // is faded out over 60 ms and retired, whatever the reverb thinks.
        if self.off_age != u64::MAX && self.age.saturating_sub(self.off_age) > self.tail_limit {
            self.fade -= self.fade_step;
            if self.fade <= 0.0 {
                self.fade = 0.0;
                self.active = false;
            }
        }

        // Energy retirement, measured before `level` so that automating the
        // output fader to zero does not kill every held note, and debounced
        // over SILENCE_HOLD_SECONDS so a gap between events cannot kill one
        // either (retirement is irreversible - see SILENCE_HOLD_SECONDS).
        self.follow = self.follow * self.follow_coef + x.abs() * (1.0 - self.follow_coef);
        if self.age > self.min_age && self.follow < SILENCE {
            self.silent = self.silent.saturating_add(1);
            if self.silent >= self.silent_needed {
                self.active = false;
            }
        } else {
            self.silent = 0;
        }

        let lvl = if p.level.is_finite() {
            p.level.clamp(0.0, 2.0)
        } else {
            1.0
        };
        clamp_out(soft_clip(x * self.fade * lvl))
    }

    // -----------------------------------------------------------------------
    // Block pool. `get_or_insert_with` allocates at most once per block per
    // voice; every accessor is safe to call from note_on and never from render.
    // -----------------------------------------------------------------------

    fn need_piano(&mut self) -> &mut PianoVoice {
        let sr = self.sample_rate;
        self.piano
            .get_or_insert_with(|| Box::new(PianoVoice::new(sr)))
    }
    fn need_modal(&mut self) -> &mut ModalVoice {
        let sr = self.sample_rate;
        self.modal
            .get_or_insert_with(|| Box::new(ModalVoice::new(sr)))
    }
    fn need_string(&mut self) -> &mut StringVoice {
        let sr = self.sample_rate;
        self.string
            .get_or_insert_with(|| Box::new(StringVoice::new(sr)))
    }
    fn need_bowed(&mut self) -> &mut BowedVoice {
        let sr = self.sample_rate;
        self.bowed
            .get_or_insert_with(|| Box::new(BowedVoice::new(sr)))
    }
    fn need_vocal(&mut self) -> &mut VocalVoice {
        let sr = self.sample_rate;
        self.vocal
            .get_or_insert_with(|| Box::new(VocalVoice::new(sr)))
    }
    fn need_wind(&mut self) -> &mut WindVoice {
        let sr = self.sample_rate;
        self.wind
            .get_or_insert_with(|| Box::new(WindVoice::new(sr)))
    }
    fn need_verb(&mut self) -> &mut ShimmerReverb {
        let sr = self.sample_rate;
        self.verb
            .get_or_insert_with(|| Box::new(ShimmerReverb::new(sr, SEED ^ 0xA101)))
    }
    fn need_bank(&mut self) -> &mut ResonatorBank {
        let sr = self.sample_rate;
        self.bank
            .get_or_insert_with(|| Box::new(ResonatorBank::new(sr, 12, SEED ^ 0xA202)))
    }
    fn need_grain(&mut self) -> &mut GranularStutter {
        let sr = self.sample_rate;
        self.grain
            .get_or_insert_with(|| Box::new(GranularStutter::new(sr, SEED ^ 0xA303)))
    }
    fn need_freeze(&mut self) -> &mut SpectralFreeze {
        let sr = self.sample_rate;
        self.freeze
            .get_or_insert_with(|| Box::new(SpectralFreeze::new(sr, SEED ^ 0xA404)))
    }
    fn need_swell(&mut self) -> &mut ReverseSwell {
        let sr = self.sample_rate;
        self.swell
            .get_or_insert_with(|| Box::new(ReverseSwell::new(sr)))
    }
    fn need_tape(&mut self) -> &mut TapeWowFlutter {
        let sr = self.sample_rate;
        self.tape
            .get_or_insert_with(|| Box::new(TapeWowFlutter::new(sr, SEED ^ 0xA505)))
    }
    fn need_comb(&mut self) -> &mut CombDrift {
        let sr = self.sample_rate;
        self.comb
            .get_or_insert_with(|| Box::new(CombDrift::new(sr, SEED ^ 0xA606)))
    }
    fn need_air(&mut self) -> &mut AirBloom {
        let sr = self.sample_rate;
        self.air
            .get_or_insert_with(|| Box::new(AirBloom::new(sr, SEED ^ 0xA707)))
    }
    fn need_shifters(&mut self) {
        let sr = self.sample_rate;
        self.shift_a
            .get_or_insert_with(|| Box::new(PitchShifter::new(sr, 55.0)));
        self.shift_b
            .get_or_insert_with(|| Box::new(PitchShifter::new(sr, 55.0)));
    }

    // Per-sample block accessors. Each borrows one field for the length of the
    // call, which keeps chained processing free of intermediate borrows.
    #[inline]
    fn verb_wet(&mut self, x: f32) -> f32 {
        match self.verb.as_mut() {
            Some(b) => b.process(x),
            None => 0.0,
        }
    }
    #[inline]
    fn bank_wet(&mut self, x: f32) -> f32 {
        match self.bank.as_mut() {
            Some(b) => b.process(x),
            None => 0.0,
        }
    }
    #[inline]
    fn comb_thru(&mut self, x: f32) -> f32 {
        match self.comb.as_mut() {
            Some(b) => b.process(x),
            None => x,
        }
    }
    #[inline]
    fn tape_thru(&mut self, x: f32) -> f32 {
        match self.tape.as_mut() {
            Some(b) => b.process(x),
            None => x,
        }
    }
    #[inline]
    fn grain_thru(&mut self, x: f32) -> f32 {
        match self.grain.as_mut() {
            Some(b) => b.process(x),
            None => x,
        }
    }
    #[inline]
    fn freeze_thru(&mut self, x: f32) -> f32 {
        match self.freeze.as_mut() {
            Some(b) => b.process(x),
            None => x,
        }
    }
    #[inline]
    fn air_wet(&mut self, x: f32) -> f32 {
        match self.air.as_mut() {
            Some(b) => b.air(x),
            None => 0.0,
        }
    }
    /// The reverse-swell layer alone. `ReverseSwell::process` returns
    /// `dry + wet`, and the dry path through it is bit-identical, so
    /// subtracting the input isolates the backwards layer exactly.
    #[inline]
    fn swell_wet(&mut self, x: f32) -> f32 {
        match self.swell.as_mut() {
            Some(b) => b.process(x) - x,
            None => 0.0,
        }
    }

    /// Nyquist-safe low-pass update, for the kinds that sweep a filter.
    #[inline]
    fn set_lp(&mut self, hz: f32, q: f32) {
        let sr = self.sample_rate;
        let f = if hz.is_finite() {
            hz.clamp(20.0, sr * 0.45)
        } else {
            1000.0
        };
        self.lp.lowpass(f, q, sr);
    }

    // =======================================================================
    // === KIND: Pale Hymnal =================================================
    // Grand piano struck soft, fed into a chord-tuned sympathetic bank whose
    // modes are detuned against each other, then a mild upward shimmer. The
    // bank is what keeps singing after the hammer has gone quiet.
    // =======================================================================

    fn on_pale_hymnal(&mut self, p: &SignatureParams) {
        let (f, v, sr) = (self.freq, self.vel, self.sample_rate);
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (res, shim, space) = (m(p.resonance), m(p.shimmer), m(p.space));

        self.piano_p = PianoParams {
            kind: PianoKind::GrandPiano,
            hardness: 0.08 + 0.45 * tone,
            decay: 1.2 + 2.2 * decay,
            body: 0.9,
            detune: 1.0 + 1.5 * drift,
            hammer_noise: 0.35,
            inharmonicity: 1.0,
            // ⚠ The baseline knee: this kind is built on the grand's
            // *sustained* prompt sound, not on a struck attack. See
            // `PianoParams::prompt_decay`.
            prompt_decay: 1.0,
            damp: 1.0,
            // The classic voice: this kind is built on it. See `PianoParams::acoustic`.
            acoustic: false,
            release: 4.0,
            // Held pedal: the point of this kind is that nothing ever quite stops.
            sustain_pedal: true,
            repedal: false,
            level: 1.0,
        };

        let t60 = 1.5 + 7.0 * decay;
        {
            let b = self.need_bank();
            b.reset();
            b.set_count(10);
            b.set_root(f);
            // Minor-add9 stack: the interval set that makes a piano bloom read
            // as "haunted" rather than as a chorus.
            b.set_chord(&[0.0, 7.0, 10.0, 14.0, 19.0]);
            b.set_decay(t60);
            b.set_decay_tilt(0.45);
            b.set_spread(4.0 + 26.0 * drift);
            b.set_excite(2.5 + 6.0 * res);
            b.set_mix(1.0);
            // The struck path needs the same correction as the driven one, at
            // half the exponent: the energy `strike()` deposits in the mode
            // states rings on for T60 regardless of rate, but the bank sums
            // more of it back out per second the faster it runs.
            b.strike(0.30 * v * (BANK_SR_REF / sr).sqrt().clamp(0.3, 1.6));
        }
        self.st_hymnal = HymnalState {
            // No T60 compensation here, deliberately. This bank is driven by a
            // struck, decaying piano sitting on its own tunings rather than by
            // noise: measured across the whole `decay` range the cloud's peak
            // moves by under 20% on its own, so the `(5/T60)` compensation that
            // the noise-driven kinds need was not correcting a 5x error here,
            // it was *creating* one - at `decay = 0` it multiplied the cloud by
            // 3 and pushed the kind 8.6 dB into the output clipper at every
            // sample rate. `decay` is still not a volume control; it never was.
            cloud: 4.6 * (0.6 + 0.4 * res),
            // The sample rate is a different story, and it needed the opposite
            // treatment from the cloud gain. The energy `strike()` puts
            // straight into the mode states is rate-independent, so the initial
            // bloom measured the same at 44.1 and 192 kHz - but the part of the
            // cloud the hammer *drives* through the bank grew with the rate,
            // leaving the sustained tail 7.6 dB hot at 96 kHz and 12.2 dB hot
            // at 192 kHz. Compensating the drive rather than the output flattens
            // the tail without touching the attack.
            drive: 0.8 * (BANK_SR_REF / sr).clamp(0.2, 2.0),
        };
        {
            let r = self.need_verb();
            r.reset();
            r.set_size(1.1);
            r.set_decay(2.0 + 7.0 * space);
            r.set_shimmer(0.15 + 0.45 * shim);
            r.set_shimmer_pitch(12.0);
            r.set_damping(2500.0 + 6000.0 * tone);
            r.set_mix(1.0);
        }
        let pp = self.piano_p.clone();
        self.need_piano();
        if let Some(voice) = self.piano.as_mut() {
            voice.reset();
            voice.note_on(f, v, &pp, &mut self.rng);
        }
    }

    #[inline]
    fn render_pale_hymnal(&mut self, p: &SignatureParams) -> f32 {
        let src = match self.piano.as_mut() {
            Some(v) => v.render(&self.piano_p),
            None => 0.0,
        };
        let res = self.bank_wet(src * self.st_hymnal.drive);
        let body = src * 0.34 + res * self.st_hymnal.cloud;
        let wet = self.verb_wet(body * 0.55);
        (body * 0.70 + wet * (0.25 + 0.65 * m(p.space))) * 0.237
    }

    // =======================================================================
    // === KIND: Augury ======================================================
    // The bell is struck immediately but almost silently; that ghost strike is
    // what fills the reverse-swell buffer. One swell-length later the swell
    // fires and plays the bell's own opening backwards, rising and brightening,
    // and at twice the swell length the bell is struck for real. So the arrival
    // genuinely precedes the impact, at the cost of a documented pre-roll of
    // 2 * swell length (0.2 s..1.0 s over the `attack` range).
    // =======================================================================

    fn on_augury(&mut self, p: &SignatureParams) {
        let (f, v, sr) = (self.freq, self.vel, self.sample_rate);
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (res, shim, space, attack) = (m(p.resonance), m(p.shimmer), m(p.space), m(p.attack));

        self.modal_p = ModalParams {
            kind: ModalKind::TubularBell,
            decay: 0.9 + 2.0 * decay,
            brightness: 0.5 + 0.5 * tone,
            inharmonicity: 0.2 * drift,
            damping: 0.0,
            mallet_noise: 0.6,
            tremolo_rate: 5.5,
            tremolo_depth: 0.0,
            level: 1.0,
        };

        let len = 0.10 + 0.40 * attack;
        {
            let s = self.need_swell();
            s.reset();
            s.set_length(len);
            s.set_sweep(140.0, 2500.0 + 9000.0 * tone);
            s.set_curve(2.2);
            s.set_mix(1.0);
            s.trigger_in(len);
        }
        {
            let r = self.need_verb();
            r.reset();
            r.set_size(1.4);
            r.set_decay(3.0 + 8.0 * space);
            r.set_shimmer(0.2 + 0.5 * shim);
            r.set_shimmer_pitch(12.0);
            r.set_damping(4500.0 + 8000.0 * tone);
            r.set_mix(1.0);
        }
        self.st_augury = AuguryState {
            strike_at: (2.0 * len * sr) as u64,
            struck: false,
            ghost: 0.09 + 0.10 * res,
        };
        // Do not retire during the near-silent pre-roll.
        self.min_age = (2.0 * len * sr) as u64 + (0.4 * sr) as u64;

        let mp = self.modal_p.clone();
        self.need_modal();
        if let Some(voice) = self.modal.as_mut() {
            voice.reset();
            voice.note_on(f, v * 0.85, &mp, &mut self.rng);
        }
    }

    #[inline]
    fn render_augury(&mut self, p: &SignatureParams) -> f32 {
        let raw = match self.modal.as_mut() {
            Some(v) => v.render(&self.modal_p),
            None => 0.0,
        };
        let rev = self.swell_wet(raw);
        let direct = if self.st_augury.struck {
            raw
        } else {
            raw * self.st_augury.ghost
        };
        let body = direct + rev * 1.15;
        let wet = self.verb_wet(body * 0.55);
        let out = (body * 0.75 + wet * (0.3 + 0.7 * m(p.space))) * 1.25;

        if !self.st_augury.struck && self.age >= self.st_augury.strike_at {
            self.st_augury.struck = true;
            let (f, v) = (self.freq, self.vel);
            let mp = self.modal_p.clone();
            if let Some(voice) = self.modal.as_mut() {
                voice.note_on(f, v, &mp, &mut self.rng);
            }
        }
        out
    }

    // =======================================================================
    // === KIND: Glasswake ===================================================
    // A small bowed section played hard against the bridge (sul ponticello, so
    // the fundamental is weak and the upper partials dominate) into a large
    // reverb running most of its loop budget through the octave-up shifter.
    // The tail therefore keeps climbing for as long as the bow keeps feeding it.
    // =======================================================================

    fn on_glasswake(&mut self, p: &SignatureParams) {
        let (f, v) = (self.freq, self.vel);
        let (tone, drift, air) = (m(p.tone), m(p.drift), m(p.air));
        let (shim, space, motion, attack) = (m(p.shimmer), m(p.space), m(p.motion), m(p.attack));

        self.bowed_p = BowedParams {
            kind: BowedKind::SoloStrings,
            bow_pressure: 0.2 + 0.35 * tone,
            // Low `bow_position` is near the bridge: thin, glassy, harmonic-rich.
            bow_position: 0.05 + 0.12 * (1.0 - tone),
            bow_noise: 0.7 + 0.8 * air,
            brightness: 0.5 + 0.45 * tone,
            vibrato_rate: 4.5 + 2.0 * motion,
            vibrato_depth: 5.0 + 20.0 * drift,
            vibrato_delay: 0.6,
            attack: 0.15 + 0.6 * attack,
            release: 0.35,
            section_size: 2,
            detune: 4.0 + 18.0 * drift,
            humanize: 0.5,
        };
        {
            let r = self.need_verb();
            r.reset();
            r.set_size(1.6);
            r.set_decay(6.0 + 18.0 * space);
            r.set_shimmer(0.55 + 0.45 * shim);
            r.set_shimmer_pitch(12.0);
            r.set_damping(4000.0 + 8000.0 * tone);
            r.set_mix(1.0);
        }
        let bp = self.bowed_p.clone();
        self.need_bowed();
        if let Some(voice) = self.bowed.as_mut() {
            voice.reset();
            voice.note_on(f, v, &bp, &mut self.rng);
        }
    }

    #[inline]
    fn render_glasswake(&mut self, _p: &SignatureParams) -> f32 {
        let src = match self.bowed.as_mut() {
            Some(v) => v.render(&self.bowed_p),
            None => 0.0,
        };
        let wet = self.verb_wet(src * 0.5);
        (src * 0.30 + wet * 0.95) * 2.2
    }

    // =======================================================================
    // === KIND: Wound Mechanism =============================================
    // Music-box combs through a badly worn transport: deep wow, audible
    // flutter, tape saturation and HF loss, plus two mechanical touches the
    // tape block cannot give - a filtered cylinder tick locked to the comb
    // rate, and seeded dropouts where the drive slips and the sound nearly
    // vanishes for a few tens of milliseconds. Deliberately dry: the fault is
    // the sound, and a reverb would hide it.
    // =======================================================================

    fn on_wound_mechanism(&mut self, p: &SignatureParams) {
        let (f, v, sr) = (self.freq, self.vel, self.sample_rate);
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (air, motion) = (m(p.air), m(p.motion));

        self.modal_p = ModalParams {
            kind: ModalKind::MusicBox,
            decay: 0.7 + 1.6 * decay,
            brightness: 0.35 + 0.5 * tone,
            inharmonicity: 0.1 * drift,
            damping: 0.0,
            mallet_noise: 1.0,
            tremolo_rate: 5.5,
            tremolo_depth: 0.0,
            level: 1.0,
        };
        {
            let t = self.need_tape();
            t.reset();
            t.set_wow(0.35 + 1.2 * motion, 1.5 + 9.0 * drift);
            t.set_flutter(5.0 + 12.0 * motion, 0.15 + 1.2 * drift);
            t.set_saturation(0.15 + 0.4 * air);
            t.set_hf_loss(1800.0 + 7000.0 * tone);
            t.set_mix(1.0);
        }
        // Cylinder tick: a short band-passed noise click on every comb pass.
        self.bp
            .bandpass((2200.0 + 3000.0 * tone).min(sr * 0.45), 3.0, sr);
        let tick_hz = 1.5 + 7.0 * motion;
        self.st_mech = MechState {
            gain: 1.0,
            smooth: (1.0 / (0.008 * sr)).min(1.0),
            drop_left: 0,
            next_drop: (self.rng.range(0.25, 1.6) * sr) as u64,
            drop_len: (self.rng.range(0.02, 0.09) * sr) as u64,
            gap: ((1.2 - 0.9 * drift).max(0.15) * sr) as u64,
            tick_phase: 0.0,
            tick_inc: tick_hz / sr,
            tick_env: 0.0,
            tick_coef: (-6.9078 / (0.006 * sr)).exp(),
            tick_amp: 0.04 + 0.22 * air,
        };

        let mp = self.modal_p.clone();
        self.need_modal();
        if let Some(voice) = self.modal.as_mut() {
            voice.reset();
            voice.note_on(f, v, &mp, &mut self.rng);
        }
    }

    #[inline]
    fn render_wound_mechanism(&mut self, _p: &SignatureParams) -> f32 {
        let raw = match self.modal.as_mut() {
            Some(v) => v.render(&self.modal_p),
            None => 0.0,
        };
        self.st_mech.tick_phase += self.st_mech.tick_inc;
        if self.st_mech.tick_phase >= 1.0 {
            self.st_mech.tick_phase -= 1.0;
            self.st_mech.tick_env = 1.0;
        }
        let tick =
            self.bp.process(self.rng.bipolar()) * self.st_mech.tick_env * self.st_mech.tick_amp;
        self.st_mech.tick_env *= self.st_mech.tick_coef;

        let x = self.tape_thru(raw + tick);

        // Dropout scheduler: deterministic from the note seed.
        let target = if self.st_mech.drop_left > 0 {
            self.st_mech.drop_left -= 1;
            0.05
        } else {
            if self.age >= self.st_mech.next_drop {
                self.st_mech.drop_left = self.st_mech.drop_len;
                let sr = self.sample_rate;
                self.st_mech.drop_len = (self.rng.range(0.02, 0.09) * sr) as u64;
                self.st_mech.next_drop = self.age
                    + self.st_mech.gap
                    + (self.rng.next_f32() * self.st_mech.gap as f32) as u64;
            }
            1.0
        };
        self.st_mech.gain += (target - self.st_mech.gain) * self.st_mech.smooth;
        x * self.st_mech.gain * 1.15
    }

    // =======================================================================
    // === KIND: The Next Room ===============================================
    // A choir on "oo" morphing to a closed hum, then the wall: a resonant
    // low-pass parked in the vowel-formant region with a drifting cutoff (so
    // the formants survive and everything above them does not), a high-pass to
    // strip the rumble a wall would not pass, a slow wide comb for the
    // reflections in between, and a very dark room with almost no shimmer.
    // =======================================================================

    fn on_next_room(&mut self, p: &SignatureParams) {
        let (f, v, sr) = (self.freq, self.vel, self.sample_rate);
        let (tone, drift, air) = (m(p.tone), m(p.drift), m(p.air));
        let (shim, space, motion, attack) = (m(p.shimmer), m(p.space), m(p.motion), m(p.attack));

        let mut vp = VocalParams::for_kind(VocalKind::Choir);
        vp.vowel = Vowel::Oo;
        vp.vowel_to = Vowel::Mm;
        vp.vowel_morph = 0.25 + 0.5 * motion;
        vp.morph_rate = 0.06 + 0.30 * motion;
        vp.breath = 0.2 + 0.4 * air;
        vp.voices = 4;
        vp.spread = 1.0;
        vp.brightness = 0.15 + 0.35 * tone;
        vp.vibrato_depth = 15.0 + 45.0 * drift;
        vp.attack = 0.12 + 0.4 * attack;
        vp.release = 0.5;
        vp.level = 1.0;
        self.vocal_p = vp;

        self.set_lp(320.0 + 900.0 * tone, 1.3);
        self.hp.highpass((150.0f32).min(sr * 0.45), 0.707, sr);
        self.drift_a.set_rate(0.09 + 0.25 * motion, sr);
        {
            let c = self.need_comb();
            c.reset();
            c.set_base_delay(16.0);
            c.set_depth(6.0 + 6.0 * drift);
            c.set_rate(0.10 + 0.35 * motion);
            c.set_feedback(0.35);
            // Fully aperiodic. Partly because a wall's reflections are not a
            // chorus sweep, and partly because the comb's sine LFO is the one
            // piece of its state that `CombDrift::reset` does not rewind: at
            // 0.85 a re-used voice restarted this kind with the sweep mid-cycle
            // and came up to 1.9x the level of a fresh one. At 1.0 the movement
            // comes entirely from the `Drift` walk, which does rewind.
            c.set_drift(1.0);
            c.set_mix(0.4);
        }
        {
            let r = self.need_verb();
            r.reset();
            r.set_size(1.8);
            r.set_decay(3.0 + 8.0 * space);
            r.set_shimmer(0.05 + 0.20 * shim);
            r.set_shimmer_pitch(12.0);
            r.set_damping(500.0 + 1500.0 * tone);
            r.set_mix(1.0);
        }
        let vpc = self.vocal_p.clone();
        self.need_vocal();
        if let Some(voice) = self.vocal.as_mut() {
            voice.reset();
            voice.note_on(f, v, &vpc, &mut self.rng);
        }
    }

    #[inline]
    fn render_next_room(&mut self, p: &SignatureParams) -> f32 {
        let src = match self.vocal.as_mut() {
            Some(v) => v.render(&self.vocal_p),
            None => 0.0,
        };
        // The wall breathes: the cutoff wanders, which is what stops this
        // sounding like a static low-pass on a choir sample.
        let d = self.drift_a.process();
        if self.ctl == 0 {
            let base = 320.0 + 900.0 * m(p.tone);
            self.set_lp(base * (1.0 + 0.3 * d), 1.3);
        }
        let x = self.hp.process(self.lp.process(src));
        let x = self.comb_thru(x);
        let wet = self.verb_wet(x * 0.6);
        (x * 0.5 + wet * (0.45 + 0.55 * m(p.space))) * 2.95
    }

    // =======================================================================
    // === KIND: Oxide Bloom =================================================
    // No instrument at all: a burst of band-passed noise poured into a heavily
    // inharmonic resonator bank. Because the bank's drive is normalised by
    // (1 - pole radius), broadband noise excites every mode a little and the
    // bank picks its own pitches out of it - the sound of hitting rusted metal
    // with a handful of gravel. Holding the key keeps a faint scraping wind
    // feeding it so the metal keeps finding new partials.
    // =======================================================================

    fn on_oxide_bloom(&mut self, p: &SignatureParams) {
        let (f, v, sr) = (self.freq, self.vel, self.sample_rate);
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (res, shim, space, air) = (m(p.resonance), m(p.shimmer), m(p.space), m(p.air));

        let t60 = 2.0 + 9.0 * decay;
        {
            let b = self.need_bank();
            b.reset();
            b.set_count(16);
            // Above the played note: bright and plate-like, well clear of Bowed
            // Iron's register.
            b.set_root((f * 1.6).clamp(20.0, 8000.0));
            b.set_tuning(BankTuning::Inharmonic);
            b.set_inharmonicity(0.014 + 0.030 * drift);
            b.set_decay(t60);
            b.set_decay_tilt(0.30);
            b.set_spread(10.0 + 60.0 * drift);
            b.set_excite(6.0 + 8.0 * res);
            b.set_mix(1.0);
        }
        // Wide exciter: a narrow band would only find two or three modes, and
        // the point is that the gravel finds all of them.
        self.bp
            .bandpass((f * 3.0).clamp(120.0, sr * 0.42), 0.45 + 0.8 * tone, sr);
        {
            let r = self.need_verb();
            r.reset();
            r.set_size(1.3);
            r.set_decay(2.5 + 7.0 * space);
            r.set_shimmer(0.15 + 0.35 * shim);
            r.set_shimmer_pitch(12.0);
            r.set_damping(4000.0 + 8000.0 * tone);
            r.set_mix(1.0);
        }
        self.st_oxide = OxideState {
            burst: 1.4 * (0.4 + 0.6 * v),
            coef: (-6.9078 / ((0.06 + 0.14 * (1.0 - tone)) * sr)).exp(),
            wind: 0.02 + 0.10 * air,
            // Flatten the bank's pitch dependence: a low root fits more modes
            // under Nyquist and rings louder, so compensate back toward A3.
            makeup: bank_noise_makeup(t60, sr, 0.085) * pitch_comp(f * 1.6, 0.73),
        };
    }

    #[inline]
    fn render_oxide_bloom(&mut self, p: &SignatureParams) -> f32 {
        let n = self.rng.bipolar();
        self.st_oxide.burst *= self.st_oxide.coef;
        let wind = if self.gate { self.st_oxide.wind } else { 0.0 };
        let ex = self.bp.process(n * (self.st_oxide.burst + wind));
        let r = self.bank_wet(ex) * self.st_oxide.makeup;
        let wet = self.verb_wet(r * 0.5);
        (r * 0.9 + wet * (0.2 + 0.6 * m(p.space))) * 0.95
    }

    // =======================================================================
    // === KIND: Leviathan ===================================================
    // A sub that breathes. The played note is folded down into the sub octave,
    // three partials give it a body the speaker can actually reproduce, and two
    // independent random walks move the pitch (tens of cents) and the resonant
    // low-pass corner. A slow amplitude sag tied to the cutoff walk supplies
    // the "breath". Saturation adds the harmonics a real sub needs to be
    // audible on small speakers.
    // =======================================================================

    fn on_leviathan(&mut self, p: &SignatureParams) {
        let sr = self.sample_rate;
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (res, air, motion, attack) = (m(p.resonance), m(p.air), m(p.motion), m(p.attack));

        // Fold to the sub register: this kind is a bass, whatever key it is
        // played from. The loop is bounded (freq is clamped to 8 kHz).
        let mut f = self.freq;
        while f > 165.0 {
            f *= 0.5;
        }
        let f = f.max(20.0);

        self.osc.clear();
        self.osc.set(0, f, 1.0, sr);
        self.osc.set(1, f * 2.0, 0.26, sr);
        self.osc.set(2, f * 3.0, 0.09, sr);
        self.env.set(0.25 + 1.6 * attack, 0.8 + 3.0 * decay, sr);
        self.drift_a.set_rate(0.06 + 0.30 * motion, sr);
        self.drift_b.set_rate(0.04 + 0.22 * motion, sr);
        self.st_sub = SubState {
            cutoff: (f * 3.0 + 60.0 + 900.0 * tone).clamp(40.0, sr * 0.4),
            q: 1.2 + 3.0 * res,
            pitch_depth: 0.002 + 0.020 * drift,
            sat: 0.08 + 0.30 * air,
        };
        let (c, q) = (self.st_sub.cutoff, self.st_sub.q);
        self.set_lp(c, q);
    }

    #[inline]
    fn render_leviathan(&mut self, _p: &SignatureParams) -> f32 {
        let dp = self.drift_a.process();
        let dc = self.drift_b.process();
        if self.ctl == 0 {
            let c = self.st_sub.cutoff * (1.0 + 0.55 * dc);
            let q = self.st_sub.q;
            self.set_lp(c, q);
        }
        let s = self
            .osc
            .process((1.0 + dp * self.st_sub.pitch_depth) * self.bend);
        let e = self.env.process();
        let breath = 0.82 + 0.18 * dc;
        let x = self
            .lp
            .process(s * e * breath * 0.55 * (0.5 + 0.5 * self.vel));
        saturate(x, self.st_sub.sat) * 1.15
    }

    // =======================================================================
    // === KIND: Shatterpeal =================================================
    // A church bell fed straight into the granulator with short grains, heavy
    // position jitter and a high reverse probability, so the peal is torn into
    // fragments that keep re-arriving out of order. A little dry bell is kept
    // underneath so the debris still has an object to belong to.
    // =======================================================================

    fn on_shatterpeal(&mut self, p: &SignatureParams) {
        let (f, v) = (self.freq, self.vel);
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (grain, shim, space, motion) = (m(p.grain), m(p.shimmer), m(p.space), m(p.motion));

        self.modal_p = ModalParams {
            kind: ModalKind::ChurchBell,
            decay: 0.8 + 2.0 * decay,
            brightness: 0.35 + 0.55 * tone,
            inharmonicity: 0.15 * drift,
            damping: 0.0,
            mallet_noise: 0.8,
            tremolo_rate: 5.5,
            tremolo_depth: 0.0,
            level: 1.0,
        };
        {
            let g = self.need_grain();
            g.reset();
            g.set_grain_size(0.008 + 0.14 * grain);
            g.set_density(3.0 + 32.0 * motion);
            g.set_pitch(0.0);
            g.set_jitter(0.02 + 0.30 * drift, 0.5 + 6.0 * drift);
            g.set_reverse_chance(0.15 + 0.5 * drift);
            g.set_spray(0.45 + 0.5 * motion);
            g.set_mix(1.0);
        }
        {
            let r = self.need_verb();
            r.reset();
            r.set_size(1.2);
            r.set_decay(2.0 + 6.0 * space);
            r.set_shimmer(0.2 + 0.4 * shim);
            r.set_shimmer_pitch(12.0);
            r.set_damping(3000.0 + 6000.0 * tone);
            r.set_mix(1.0);
        }
        let mp = self.modal_p.clone();
        self.need_modal();
        if let Some(voice) = self.modal.as_mut() {
            voice.reset();
            voice.note_on(f, v, &mp, &mut self.rng);
        }
    }

    #[inline]
    fn render_shatterpeal(&mut self, p: &SignatureParams) -> f32 {
        let raw = match self.modal.as_mut() {
            Some(v) => v.render(&self.modal_p),
            None => 0.0,
        };
        let g = self.grain_thru(raw);
        let x = raw * (0.08 + 0.15 * (1.0 - m(p.grain))) + g * 0.95;
        let wet = self.verb_wet(x * 0.5);
        (x * 0.75 + wet * (0.25 + 0.6 * m(p.space))) * 1.7
    }

    // =======================================================================
    // === KIND: Filament ====================================================
    // Four stretched partials four octaves above the played note, amplitude-
    // trembled by a fast random walk, decaying under a slow bloom of narrow-
    // band air. The air follower is driven harder than the tone and released
    // much more slowly, so as the filament burns out the noise it was hiding
    // is left behind: the tone literally decays into air.
    // =======================================================================

    fn on_filament(&mut self, p: &SignatureParams) {
        let sr = self.sample_rate;
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (res, air, motion, attack) = (m(p.resonance), m(p.air), m(p.motion), m(p.attack));

        // Two octaves up, folded back down if that would approach Nyquist.
        let mut f = self.freq * 4.0;
        while f > sr * 0.12 {
            f *= 0.5;
        }
        self.osc.clear();
        self.osc.set(0, f, 1.0, sr);
        self.osc.set(1, f * 2.71, 0.45, sr);
        self.osc.set(2, f * 4.37, 0.26, sr);
        self.osc.set(3, f * 6.93, 0.13, sr);
        self.env.set(0.02 + 0.25 * attack, 0.5 + 2.5 * decay, sr);
        self.drift_a.set_rate(3.0 + 9.0 * motion, sr);
        {
            let a = self.need_air();
            a.reset();
            a.set_response(0.12, 1.0 + 2.5 * decay);
            a.set_amount(0.5 + 0.5 * air);
            a.set_tone(3000.0 + 6000.0 * tone);
            a.set_q(1.2 + 4.0 * res);
        }
        self.st_filament.pitch_depth = 0.0005 + 0.006 * drift;
    }

    #[inline]
    fn render_filament(&mut self, p: &SignatureParams) -> f32 {
        let tr = self.drift_a.process();
        let trem = 1.0 - (0.12 + 0.5 * m(p.motion)) * (0.5 + 0.5 * tr);
        let e = self.env.process();
        let tone = self
            .osc
            .process((1.0 + tr * self.st_filament.pitch_depth) * self.bend)
            * e
            * trem
            * 0.30;
        let a = self.air_wet(tone * 3.0);
        let air_amt = m(p.air);
        (tone * (0.40 + 0.60 * (1.0 - air_amt)) + a * (1.2 + 1.8 * air_amt)) * 0.77
    }

    // =======================================================================
    // === KIND: Nave Inhale =================================================
    // A drawbar organ with a long convex swell, doubled by a genuine reverse
    // layer (the ReverseSwell reads its own first seconds backwards) and
    // dropped into a very large, very dark room. The reversal plus the room's
    // pre-delay is what makes the whole thing feel like it is being inhaled
    // rather than played.
    // =======================================================================

    fn on_nave_inhale(&mut self, p: &SignatureParams) {
        let sr = self.sample_rate;
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (res, shim, space, attack) = (m(p.resonance), m(p.shimmer), m(p.space), m(p.attack));

        let f = self.freq;
        self.osc.clear();
        // Classic drawbar ratios; the upper ones brighten with `tone`.
        let ratios = [1.0f32, 2.0, 3.0, 4.0, 6.0, 8.0];
        let amps = [1.0f32, 0.50, 0.34, 0.26, 0.16, 0.10];
        for i in 0..ratios.len() {
            let a = amps[i] * if i >= 3 { 0.3 + 1.2 * tone } else { 1.0 };
            self.osc.set(i, f * ratios[i], a, sr);
        }
        self.env.set(0.6 + 2.0 * attack, 0.7 + 2.5 * decay, sr);
        self.drift_a.set_rate(0.11, sr);

        let len = 0.5 + 1.5 * attack;
        {
            let s = self.need_swell();
            s.reset();
            s.set_length(len);
            s.set_sweep(120.0, 1800.0 + 7000.0 * tone);
            s.set_curve(2.8);
            s.set_mix(1.0);
            s.trigger_in(len);
        }
        {
            let r = self.need_verb();
            r.reset();
            r.set_size(2.0);
            r.set_decay(4.0 + 16.0 * space);
            r.set_shimmer(0.10 + 0.40 * shim);
            r.set_shimmer_pitch(12.0);
            r.set_damping(1200.0 + 5000.0 * tone);
            r.set_mix(1.0);
        }
        self.st_nave = NaveState {
            pitch_depth: 0.0008 + 0.004 * drift,
            reverse: 0.8 + 0.9 * res,
            trem_phase: 0.0,
            trem_inc: (3.5 + 4.0 * m(p.motion)) / sr,
            // A real tremulant dumps wind pressure hard - it is a valve, not a
            // gentle LFO. The old 0.10..0.38 depth was too polite to survive
            // the reverb, which left this kind as a smooth featureless swell:
            // the only thing separating it from Bowed Iron's swell was where
            // its energy sat in the spectrum, and once both were dropped into
            // large dark rooms even that closed up. The flutter is the one cue
            // that says "wind through pipes" rather than "sustained noise".
            trem_depth: 0.15 + 0.45 * m(p.motion),
        };
        self.min_age = ((len + 0.6) * sr) as u64;
    }

    #[inline]
    fn render_nave_inhale(&mut self, p: &SignatureParams) -> f32 {
        let d = self.drift_a.process();
        let e = self.env.process();
        self.st_nave.trem_phase += self.st_nave.trem_inc;
        if self.st_nave.trem_phase >= 1.0 {
            self.st_nave.trem_phase -= 1.0;
        }
        let trem = 1.0 - self.st_nave.trem_depth * (0.5 - 0.5 * psin(self.st_nave.trem_phase));
        let s = self
            .osc
            .process((1.0 + d * self.st_nave.pitch_depth) * self.bend)
            * e
            * trem
            * 0.26;
        let rev = self.swell_wet(s);
        let body = s + rev * self.st_nave.reverse;
        let wet = self.verb_wet(body * 0.55);
        (body * 0.6 + wet * (0.5 + 0.5 * m(p.space))) * 2.36
    }

    // =======================================================================
    // === KIND: Drowned Lyre ================================================
    // A harp under water: a resonant low-pass whose corner wanders (the water
    // is moving, not a fixed blanket), a deep slow comb for the refraction
    // wobble, and a dark short room. The comb's drift is what detunes the
    // sustain, so the note goes gently out of tune as it sinks.
    // =======================================================================

    fn on_drowned_lyre(&mut self, p: &SignatureParams) {
        let (f, v, sr) = (self.freq, self.vel, self.sample_rate);
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (grain, shim, space, motion) = (m(p.grain), m(p.shimmer), m(p.space), m(p.motion));

        let mut sp = StringParams::for_kind(StringKind::Harp);
        sp.damping = 0.45 + 0.35 * (1.0 - tone);
        sp.brightness = 0.10 + 0.40 * tone;
        sp.pick_hardness = 0.2;
        sp.body = 1.0;
        sp.release = 0.4 + 1.2 * decay;
        sp.variation = 0.7;
        sp.level = 1.0;
        self.string_p = sp;

        self.set_lp(350.0 + 1700.0 * tone, 1.2);
        self.drift_a.set_rate(0.12 + 0.4 * motion, sr);
        {
            let c = self.need_comb();
            c.reset();
            c.set_base_delay(9.0 + 10.0 * grain);
            c.set_depth(4.0 + 10.0 * drift);
            c.set_rate(0.12 + 0.5 * motion);
            c.set_feedback(0.45);
            // Aperiodic, for the same two reasons as The Next Room: moving
            // water is not a sine, and `CombDrift`'s sine LFO is the one part
            // of its state that `reset()` leaves running between notes.
            c.set_drift(1.0);
            c.set_mix(0.55);
        }
        {
            let r = self.need_verb();
            r.reset();
            r.set_size(1.3);
            r.set_decay(2.0 + 6.0 * space);
            r.set_shimmer(0.05 + 0.15 * shim);
            r.set_shimmer_pitch(12.0);
            r.set_damping(800.0 + 2000.0 * tone);
            r.set_mix(1.0);
        }
        let spc = self.string_p.clone();
        self.need_string();
        if let Some(voice) = self.string.as_mut() {
            voice.reset();
            voice.note_on(f, v, &spc, &mut self.rng);
        }
    }

    #[inline]
    fn render_drowned_lyre(&mut self, p: &SignatureParams) -> f32 {
        let src = match self.string.as_mut() {
            Some(v) => v.render(&self.string_p),
            None => 0.0,
        };
        let d = self.drift_a.process();
        if self.ctl == 0 {
            let base = 350.0 + 1700.0 * m(p.tone);
            self.set_lp(base * (1.0 + 0.35 * d), 1.2);
        }
        let x = self.lp.process(src);
        let x = self.comb_thru(x);
        let wet = self.verb_wet(x * 0.5);
        (x * 0.75 + wet * (0.35 + 0.55 * m(p.space))) * 4.0
    }

    // =======================================================================
    // === KIND: Loom ========================================================
    // A kalimba tine is struck once, the granulator captures it and then
    // freezes, so from that point on every sound is a re-reading of one third
    // of a second of the past. A step clock gates the grain stream and rerolls
    // the grain transposition on each step, with the hit probability below 1 -
    // the pattern is rhythmic but never settles, and never repeats a bar.
    // =======================================================================

    fn on_loom(&mut self, p: &SignatureParams) {
        let (f, v, sr) = (self.freq, self.vel, self.sample_rate);
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (grain, shim, space, motion) = (m(p.grain), m(p.shimmer), m(p.space), m(p.motion));

        self.modal_p = ModalParams {
            kind: ModalKind::Kalimba,
            decay: 0.6 + 1.4 * decay,
            brightness: 0.3 + 0.6 * tone,
            inharmonicity: 0.1 * drift,
            damping: 0.0,
            mallet_noise: 0.9,
            tremolo_rate: 5.5,
            tremolo_depth: 0.0,
            level: 1.0,
        };
        {
            let g = self.need_grain();
            g.reset();
            g.set_grain_size(0.02 + 0.12 * grain);
            g.set_density(10.0 + 55.0 * motion);
            g.set_pitch(0.0);
            g.set_jitter(0.01 + 0.15 * drift, 0.0);
            g.set_reverse_chance(0.15 + 0.45 * drift);
            g.set_spray(0.4);
            g.set_mix(1.0);
        }
        {
            let r = self.need_verb();
            r.reset();
            r.set_size(0.9);
            r.set_decay(1.5 + 5.0 * space);
            r.set_shimmer(0.1 + 0.35 * shim);
            r.set_shimmer_pitch(12.0);
            r.set_damping(2500.0 + 6000.0 * tone);
            r.set_mix(1.0);
        }
        let steps_hz = 2.0 + 12.0 * motion;
        self.st_loom = LoomState {
            phase: 0.0,
            inc: steps_hz / sr,
            gate: 0.0,
            coef: (-6.9078 / (((0.22 - 0.18 * motion).max(0.02)) * sr)).exp(),
            freeze_at: (0.30 * sr) as u64,
            frozen: false,
            hit_p: 0.45 + 0.4 * motion,
        };
        let mp = self.modal_p.clone();
        self.need_modal();
        if let Some(voice) = self.modal.as_mut() {
            voice.reset();
            voice.note_on(f, v, &mp, &mut self.rng);
        }
    }

    #[inline]
    fn render_loom(&mut self, p: &SignatureParams) -> f32 {
        let raw = match self.modal.as_mut() {
            Some(v) => v.render(&self.modal_p),
            None => 0.0,
        };
        if !self.st_loom.frozen && self.age >= self.st_loom.freeze_at {
            self.st_loom.frozen = true;
            if let Some(g) = self.grain.as_mut() {
                g.set_freeze(true);
            }
        }
        self.st_loom.phase += self.st_loom.inc;
        if self.st_loom.phase >= 1.0 {
            self.st_loom.phase -= 1.0;
            if self.rng.chance(self.st_loom.hit_p) {
                self.st_loom.gate = 1.0;
                let semi =
                    *self.rng.pick(&[0.0f32, 0.0, 12.0, -12.0, 7.0, -5.0, 19.0]) * m(p.drift);
                if let Some(g) = self.grain.as_mut() {
                    g.set_pitch(semi);
                }
            }
        }
        self.st_loom.gate *= self.st_loom.coef;
        let g = self.grain_thru(raw);
        let x = g * self.st_loom.gate + raw * 0.05;
        let wet = self.verb_wet(x * 0.45);
        (x * 0.9 + wet * (0.2 + 0.5 * m(p.space))) * 1.33
    }

    // =======================================================================
    // === KIND: Held Breath =================================================
    // A shakuhachi is played for a third of a second and then the moment is
    // captured: the freeze block takes over and the live flute is faded out
    // beneath it over 400 ms, so a single breath becomes a pad. The freeze runs
    // a finite decay (never `INFINITY`) so it always resolves, and note_off
    // releases it explicitly.
    // =======================================================================

    fn on_held_breath(&mut self, p: &SignatureParams) {
        let (f, v, sr) = (self.freq, self.vel, self.sample_rate);
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (grain, shim, space, air, motion, attack) = (
            m(p.grain),
            m(p.shimmer),
            m(p.space),
            m(p.air),
            m(p.motion),
            m(p.attack),
        );

        self.wind_p = WindParams {
            kind: WindKind::Shakuhachi,
            breath: 0.35 + 0.5 * air,
            brightness: 0.3 + 0.5 * tone,
            vibrato_rate: 4.0 + 3.0 * motion,
            vibrato_depth: 0.3 + 0.7 * drift,
            vibrato_delay: 0.2,
            attack: 0.05 + 0.25 * attack,
            release: 0.25,
            tremor: 0.4 + 0.6 * drift,
        };
        {
            let fz = self.need_freeze();
            fz.reset();
            fz.set_loop_len(0.25 + 0.9 * grain);
            fz.set_wander(0.2 + 0.8 * drift);
            fz.set_tone(900.0 + 7000.0 * tone);
            fz.set_decay(2.0 + 8.0 * decay);
            fz.set_mix(1.0);
        }
        {
            let r = self.need_verb();
            r.reset();
            r.set_size(1.7);
            r.set_decay(3.0 + 10.0 * space);
            r.set_shimmer(0.25 + 0.5 * shim);
            r.set_shimmer_pitch(12.0);
            r.set_damping(2000.0 + 6000.0 * tone);
            r.set_mix(1.0);
        }
        self.st_held = HeldState {
            freeze_at: ((0.30 + 0.5 * attack) * sr) as u64,
            frozen: false,
            src: 1.0,
            fade: 1.0 / (0.4 * sr),
        };
        self.min_age = self.st_held.freeze_at + (0.5 * sr) as u64;

        let wp = self.wind_p.clone();
        self.need_wind();
        if let Some(voice) = self.wind.as_mut() {
            voice.reset();
            voice.note_on(f, v, &wp, &mut self.rng);
        }
    }

    #[inline]
    fn render_held_breath(&mut self, p: &SignatureParams) -> f32 {
        let raw = match self.wind.as_mut() {
            Some(v) => v.render(&self.wind_p),
            None => 0.0,
        };
        if !self.st_held.frozen && self.age >= self.st_held.freeze_at {
            self.st_held.frozen = true;
            if let Some(fz) = self.freeze.as_mut() {
                fz.freeze();
            }
        }
        // Before the capture the block passes the flute through untouched; after
        // it, mix 1.0 means the output is the held layer alone.
        let held = self.freeze_thru(raw);
        if self.st_held.frozen {
            self.st_held.src = (self.st_held.src - self.st_held.fade).max(0.0);
        }
        let x = held + raw * self.st_held.src * 0.45;
        let wet = self.verb_wet(x * 0.55);
        (x * 0.7 + wet * (0.35 + 0.6 * m(p.space))) * 0.75
    }

    // =======================================================================
    // === KIND: Bowed Iron ==================================================
    // The same family as Oxide Bloom but the opposite gesture: instead of one
    // noise strike this drives a mildly inharmonic bank *continuously* with
    // wide-band friction noise whose force both wanders slowly and catches at
    // stick-slip rate. It swells rather than decays, sits well below Oxide
    // Bloom's register, and rings out only when the bow is lifted at note_off.
    // =======================================================================

    fn on_bowed_iron(&mut self, p: &SignatureParams) {
        let (f, sr) = (self.freq, self.sample_rate);
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (res, shim, space, air, motion, attack) = (
            m(p.resonance),
            m(p.shimmer),
            m(p.space),
            m(p.air),
            m(p.motion),
            m(p.attack),
        );

        let t60 = 2.0 + 8.0 * decay;
        {
            let b = self.need_bank();
            b.reset();
            b.set_count(10);
            b.set_root(f.clamp(20.0, 8000.0));
            b.set_tuning(BankTuning::Inharmonic);
            b.set_inharmonicity(0.003 + 0.010 * drift);
            b.set_decay(t60);
            b.set_decay_tilt(0.55);
            b.set_spread(4.0 + 30.0 * drift);
            b.set_excite(4.0 + 7.0 * res);
            b.set_mix(1.0);
        }
        // Broad friction colour reaching well above the root: bowing excites the
        // whole slab, not one formant, and this is what separates the timbre
        // from the sub register of Leviathan.
        self.bp.bandpass((f * 2.6).clamp(80.0, sr * 0.40), 0.45, sr);
        self.env.set(0.35 + 1.3 * attack, 0.4 + 1.8 * decay, sr);
        self.drift_a.set_rate(0.4 + 1.6 * motion, sr);
        // Stick-slip: a bow does not apply smooth force, it catches and lets go
        // several times a second. Without this the kind is just a slow swell.
        self.drift_b.set_rate(7.0 + 22.0 * motion, sr);
        {
            let r = self.need_verb();
            r.reset();
            r.set_size(1.5);
            r.set_decay(3.0 + 9.0 * space);
            r.set_shimmer(0.15 + 0.35 * shim);
            r.set_shimmer_pitch(12.0);
            r.set_damping(3500.0 + 6000.0 * tone);
            r.set_mix(1.0);
        }
        self.st_iron = IronState {
            force: 0.55 + 0.45 * air,
            makeup: bank_noise_makeup(t60, sr, 0.052) * pitch_comp(f, 1.10),
        };
    }

    #[inline]
    fn render_bowed_iron(&mut self, p: &SignatureParams) -> f32 {
        let e = self.env.process();
        let press = 0.6 + 0.4 * self.drift_a.process();
        let slip = 0.6 + 0.4 * self.drift_b.process();
        let n = self.rng.bipolar();
        let ex = self.bp.process(n) * e * press * slip * self.st_iron.force * 1.35;
        let r = self.bank_wet(ex) * self.st_iron.makeup;
        let wet = self.verb_wet(r * 0.5);
        (r * 0.95 + wet * (0.25 + 0.6 * m(p.space))) * 0.36
    }

    // =======================================================================
    // === KIND: Parallax ====================================================
    // One celeste strike into two pitch shifters whose transpositions ramp
    // apart on a smoothstep - starting in unison, ending as much as two
    // semitones either side. The rising copy is high-passed into a near, thin
    // edge and the falling one low-passed into the distance, and a slow walk
    // trades their levels, so the pair separates in depth as well as in pitch:
    // one note that audibly becomes two ghosts walking away from each other.
    // =======================================================================

    fn on_parallax(&mut self, p: &SignatureParams) {
        let (f, v, sr) = (self.freq, self.vel, self.sample_rate);
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (res, shim, space, motion) = (m(p.resonance), m(p.shimmer), m(p.space), m(p.motion));

        self.piano_p = PianoParams {
            kind: PianoKind::Celeste,
            hardness: 0.25 + 0.5 * tone,
            decay: 1.4 + 2.5 * decay,
            body: 0.8,
            detune: 0.4,
            hammer_noise: 0.5,
            inharmonicity: 1.0,
            // ⚠ **Inert, and kept only because the field is not optional.** This
            // kind is built on the grand's *sustained* prompt sound — but it runs
            // `PianoKind::Celeste`, which is `Model::Bar` with `max_strings: 1`, so
            // `note_on` gives it one copy, `ct60` becomes `[1.0, 0, 0]` and `prompt`
            // multiplies nothing. Measured 2026-09-06: moving this to 2.67 changed
            // the Pale Hymnal pair distance by 0.000. `detune` and `inharmonicity`
            // above are inert for the same reason — one copy, and `Model::Bar` takes
            // its ratios from `bar_ratio` rather than from `b`.
            prompt_decay: 1.0,
            damp: 1.0,
            acoustic: false,
            release: 3.0,
            sustain_pedal: true,
            repedal: false,
            level: 1.0,
        };
        self.need_shifters();
        if let Some(s) = self.shift_a.as_mut() {
            s.reset();
            s.set_ratio(1.0);
        }
        if let Some(s) = self.shift_b.as_mut() {
            s.reset();
            s.set_ratio(1.0);
        }
        {
            let r = self.need_verb();
            r.reset();
            r.set_size(1.0);
            r.set_decay(1.5 + 5.0 * space);
            r.set_shimmer(0.1 + 0.35 * shim);
            r.set_shimmer_pitch(12.0);
            r.set_damping(3000.0 + 6000.0 * tone);
            r.set_mix(1.0);
        }
        self.st_split = SplitState {
            t: 0.0,
            // 2.2 s to full separation at rest, 0.5 s at maximum motion.
            //
            // This used to take 4 s and reach ±112 cents at the default
            // settings, which meant that on any note shorter than about three
            // seconds - i.e. most notes - the two ghosts never got further than
            // a chorus width apart and the kind's whole gesture never fired.
            // It measured as a near-twin of Pale Hymnal for the same reason:
            // both were just a soft struck key ringing into a shimmer.
            inc: 1.0 / (((2.2 - 1.7 * motion).max(0.25)) * sr),
            // ±40 to ±300 cents. At the default `drift` the pair ends a whole
            // tone and a half apart, which is unmistakably two notes.
            // ⛔⛔ **THE FLOOR IS ±90, NOT ±40, AND THE CEILING DID NOT MOVE**
            // (2026-09-06). At ±40 this kind opened as a *chorus width* — which is
            // exactly what Pale Hymnal's sympathetic cloud already is, so at low
            // `drift` the two were a soft struck key ringing into a shimmer and
            // nothing else. ±90 is a semitone at rest: two notes, which is the
            // gesture. ±300 at full `drift` is unchanged.
            //
            // ▶ **Why this, with the depth split below.** Tonight's piano fix gave
            // `GrandPiano` its upper partials back, which walked **Pale Hymnal**
            // toward this kind; `kinds_stay_distinct_across_the_parameter_space`
            // fell to **0.280** against `MIN_SEPARATION`'s 0.30. Nothing in that fix
            // reaches a `Model::Bar` kind, so Parallax never moved — it was arrived
            // at. Mike, 2026-09-06: *"retune Parallax"*, and *"Don't lower
            // MIN_SEPARATION — it's calibrated."*
            //
            // ⚠ **Measured, because this metric is not monotonic in pitch spread.**
            // `signature_of` is a 10-segment envelope plus 8 spectral bands, each
            // unit-normalised, so only *shape* counts. ±40 → 0.280, ±90 → 0.305,
            // ±150 → **0.282**: pushing two wide detuned blooms further apart just
            // makes both wide detuned blooms. ±90 with the depth split → **0.322**,
            // which is where the pair sat before the piano fix, and the pair is no
            // longer the closest in the family (Nave Inhale / Bowed Iron, 0.318).
            cents: 90.0 + 210.0 * drift,
            ghost: 0.55 + 0.45 * res,
        };
        // Slow counter-modulation between the two ghosts: as one steps forward
        // the other recedes, so they read as two separate sources moving in a
        // room rather than as a chorus on one.
        self.drift_a.set_rate(0.15 + 0.5 * motion, sr);
        // The two ghosts are not a chorus pair: the rising one is thinned to a
        // near, bright edge and the falling one is dulled into the distance, so
        // they separate in depth as well as in pitch.
        //
        // ⛔⛔ **f×1.8 AND f×1.1, WIDENED FROM f×1.0 AND f×2.2** (2026-09-06). The
        // old pair *overlapped* — a high-pass at the fundamental and a low-pass more
        // than an octave above it leave both ghosts sharing almost their whole
        // spectrum, so the sentence above described an intention the numbers did not
        // carry out. Now the bright one starts above its own fundamental and the dull
        // one ends at it: they genuinely occupy different bands.
        //
        // ▶ **And this is the lever that moved the measurement.** `signature_of`
        // weighs 8 unit-normalised spectral bands, so shifting energy *between*
        // bands is what it can see — 0.280 → 0.311 on its own, and 0.322 with the
        // split floor above. A shimmer interval and `prompt_decay` were both tried
        // first and moved it by 0.000.
        self.hp.highpass((f * 1.8).clamp(80.0, sr * 0.45), 0.7, sr);
        self.lp.lowpass((f * 1.1).clamp(200.0, sr * 0.45), 0.7, sr);

        let pp = self.piano_p.clone();
        self.need_piano();
        if let Some(voice) = self.piano.as_mut() {
            voice.reset();
            voice.note_on(f, v, &pp, &mut self.rng);
        }
    }

    #[inline]
    fn render_parallax(&mut self, p: &SignatureParams) -> f32 {
        self.st_split.t = (self.st_split.t + self.st_split.inc).min(1.0);
        if self.ctl == 0 {
            let t = self.st_split.t;
            let s = t * t * (3.0 - 2.0 * t);
            let c = self.st_split.cents * s;
            let up = cents_to_ratio(c);
            let dn = cents_to_ratio(-c);
            if let Some(sh) = self.shift_a.as_mut() {
                sh.set_ratio(up);
            }
            if let Some(sh) = self.shift_b.as_mut() {
                sh.set_ratio(dn);
            }
        }
        let src = match self.piano.as_mut() {
            Some(v) => v.render(&self.piano_p),
            None => 0.0,
        };
        let a = match self.shift_a.as_mut() {
            Some(sh) => sh.process(src),
            None => src,
        };
        let b = match self.shift_b.as_mut() {
            Some(sh) => sh.process(src),
            None => src,
        };
        let a = self.hp.process(a);
        let b = self.lp.process(b) * 1.6;
        let sway = self.drift_a.process() * 0.45;
        let x = (a * (0.55 + sway) + b * (0.55 - sway)) * self.st_split.ghost + src * 0.08;
        let wet = self.verb_wet(x * 0.45);
        (x * 0.85 + wet * (0.2 + 0.6 * m(p.space))) * 1.05
    }

    // =======================================================================
    // === KIND: Undertow ====================================================
    // A handpan into a shimmer reverb whose pitch shifter is set an octave
    // *down*. Every pass through the loop sinks instead of rising, and a slow
    // downward low-pass sweep on the wet path pulls the tail under. It is the
    // exact inverse gesture of Glasswake and reads completely differently: the
    // room swallows the note rather than lifting it.
    // =======================================================================

    fn on_undertow(&mut self, p: &SignatureParams) {
        let (f, v, sr) = (self.freq, self.vel, self.sample_rate);
        let (tone, decay, drift) = (m(p.tone), m(p.decay), m(p.drift));
        let (shim, space) = (m(p.shimmer), m(p.space));

        self.modal_p = ModalParams {
            kind: ModalKind::Handpan,
            decay: 1.0 + 2.5 * decay,
            brightness: 0.25 + 0.5 * tone,
            inharmonicity: 0.05 * drift,
            damping: 0.0,
            mallet_noise: 0.7,
            tremolo_rate: 5.5,
            tremolo_depth: 0.0,
            level: 1.0,
        };
        {
            let r = self.need_verb();
            r.reset();
            r.set_size(1.5);
            r.set_decay(4.0 + 14.0 * space);
            r.set_shimmer(0.5 + 0.5 * shim);
            r.set_shimmer_pitch(-12.0);
            r.set_damping(1500.0 + 5000.0 * tone);
            r.set_mix(1.0);
        }
        self.st_undertow = UndertowState {
            inc: 1.0 / (((2.0 + 6.0 * decay) * sr).max(1.0)),
            t: 0.0,
            top: 2500.0 + 6000.0 * tone,
        };
        let top = self.st_undertow.top;
        self.set_lp(top, 0.8);

        let mp = self.modal_p.clone();
        self.need_modal();
        if let Some(voice) = self.modal.as_mut() {
            voice.reset();
            voice.note_on(f, v, &mp, &mut self.rng);
        }
    }

    #[inline]
    fn render_undertow(&mut self, p: &SignatureParams) -> f32 {
        let raw = match self.modal.as_mut() {
            Some(v) => v.render(&self.modal_p),
            None => 0.0,
        };
        let wet = self.verb_wet(raw * 0.6);
        self.st_undertow.t = (self.st_undertow.t + self.st_undertow.inc).min(1.0);
        if self.ctl == 0 {
            let t = self.st_undertow.t;
            let cut = 130.0 + (self.st_undertow.top - 130.0) * (1.0 - t) * (1.0 - t);
            self.set_lp(cut, 0.8);
        }
        let sunk = self.lp.process(wet);
        (raw * 0.45 + sunk * (0.8 + 0.9 * m(p.space))) * 1.15
    }
}

fn sanitize_sr(sr: f32) -> f32 {
    if sr.is_finite() && sr >= 8000.0 {
        sr.min(768_000.0)
    } else {
        44_100.0
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::magnitude_spectrum;

    /// Every kind must be inactive within this long after `note_off`.
    /// `MAX_TAIL_SECONDS` (10 s) plus the 60 ms forced fade plus slack.
    const MAX_INACTIVE_SECONDS: f32 = 11.0;

    fn maxed() -> SignatureParams {
        SignatureParams {
            kind: SignatureKind::PaleHymnal,
            resonance: 1.0,
            shimmer: 1.0,
            space: 1.0,
            drift: 1.0,
            grain: 1.0,
            tone: 1.0,
            decay: 1.0,
            air: 1.0,
            motion: 1.0,
            attack: 1.0,
            level: 1.0,
        }
    }

    fn peak(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0f32, |a, &x| a.max(x.abs()))
    }

    fn rms(buf: &[f32]) -> f32 {
        if buf.is_empty() {
            return 0.0;
        }
        (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt()
    }

    /// One macro control, by name and by mutable accessor.
    type Macro = (&'static str, fn(&mut SignatureParams) -> &mut f32);
    /// One named preset transform.
    type Preset = (&'static str, fn(&mut SignatureParams));
    /// Every kind's feature vector under every named preset.
    type SignatureGrid = Vec<(SignatureKind, Vec<(&'static str, Vec<f32>)>)>;

    /// Every field of [`SignatureParams`] except `kind`/`level`, as a mutable
    /// accessor, so a test can sweep one macro at a time.
    const MACROS: [Macro; 10] = [
        ("resonance", |p| &mut p.resonance),
        ("shimmer", |p| &mut p.shimmer),
        ("space", |p| &mut p.space),
        ("drift", |p| &mut p.drift),
        ("grain", |p| &mut p.grain),
        ("tone", |p| &mut p.tone),
        ("decay", |p| &mut p.decay),
        ("air", |p| &mut p.air),
        ("motion", |p| &mut p.motion),
        ("attack", |p| &mut p.attack),
    ];

    /// The parameter sets a level test has to cover.
    ///
    /// "All macros at 1.0" is *not* the loudest corner and never was: several
    /// kinds compensate a control by its inverse, so their worst case is one
    /// macro at 0 with the rest at 1. Pale Hymnal peaked 8.6 dB into the
    /// clipper at `decay = 0` while the all-maxed test it had to pass sat at
    /// 0.61. So: both global corners, plus every macro pulled to each end
    /// against the maxed background.
    fn param_corners() -> Vec<(String, SignatureParams)> {
        let mut out = vec![
            ("default".to_string(), SignatureParams::default()),
            ("maxed".to_string(), maxed()),
        ];
        let mut floor = maxed();
        for (_, get) in MACROS {
            *get(&mut floor) = 0.0;
        }
        out.push(("floored".to_string(), floor));
        for (name, get) in MACROS {
            for &v in &[0.0f32, 1.0] {
                let mut p = maxed();
                *get(&mut p) = v;
                out.push((format!("{}={}", name, v), p));
            }
        }
        out
    }

    /// Peak of the signal *entering* the output clipper.
    ///
    /// `render` ends in `soft_clip`, which is total and bounded to ±1 — so a
    /// peak test on the output can never fail and can never tell you whether
    /// the clipper is doing musical work. Rendering at a tiny `level` keeps
    /// `soft_clip` in its linear region (error < 0.4% below 0.1) and dividing
    /// back out recovers the true internal level. Held, not struck: the
    /// resonator/reverb kinds only reach their real peak after several seconds.
    fn internal_peak(
        k: SignatureKind,
        freq: f32,
        sr: f32,
        hold_s: f32,
        base: &SignatureParams,
    ) -> f32 {
        const L: f32 = 0.02;
        let mut p = base.clone();
        p.kind = k;
        p.level = L;
        let mut v = SignatureVoice::new(sr);
        let mut rng = Rng::new(0x1234);
        v.note_on(freq, 1.0, &p, &mut rng);
        let n = (sr * hold_s) as usize;
        let mut pk = 0.0f32;
        for _ in 0..n {
            pk = pk.max(v.render(&p).abs());
        }
        pk / L
    }

    /// Steady-state internal RMS over the second half of a held render.
    ///
    /// Half rather than a quarter, and averaged over two note seeds: the
    /// noise-excited resonator kinds are stochastic, and a short single-seed
    /// window puts several dB of estimator variance on the number - enough to
    /// fail a 4.5 dB sample-rate test on nothing at all.
    fn internal_tail_rms(
        k: SignatureKind,
        freq: f32,
        sr: f32,
        hold_s: f32,
        base: &SignatureParams,
    ) -> f32 {
        const L: f32 = 0.02;
        let mut acc = 0.0f32;
        for &seed in &[0x1234u64, 0x9E37] {
            let mut p = base.clone();
            p.kind = k;
            p.level = L;
            let mut v = SignatureVoice::new(sr);
            let mut rng = Rng::new(seed);
            v.note_on(freq, 1.0, &p, &mut rng);
            let n = (sr * hold_s) as usize;
            let mut buf = Vec::with_capacity(n);
            for _ in 0..n {
                buf.push(v.render(&p));
            }
            let half = buf.len() / 2;
            acc += rms(&buf[half..]);
        }
        acc / (2.0 * L)
    }

    /// Render one note: `hold` seconds gated, then `tail` seconds released.
    /// `note` is `(freq_hz, velocity)`, `span` is `(hold_s, tail_s)`.
    fn render_note(
        kind: SignatureKind,
        note: (f32, f32),
        sr: f32,
        span: (f32, f32),
        base: &SignatureParams,
        seed: u64,
    ) -> Vec<f32> {
        let (freq, vel) = note;
        let (hold, tail) = span;
        let mut p = base.clone();
        p.kind = kind;
        let mut v = SignatureVoice::new(sr);
        let mut rng = Rng::new(seed);
        v.note_on(freq, vel, &p, &mut rng);
        let nh = (sr * hold).max(0.0) as usize;
        let nt = (sr * tail).max(0.0) as usize;
        let mut out = Vec::with_capacity(nh + nt);
        for _ in 0..nh {
            out.push(v.render(&p));
        }
        v.note_off();
        for _ in 0..nt {
            out.push(v.render(&p));
        }
        out
    }

    #[test]
    fn every_kind_is_audible_at_several_pitches() {
        let base = SignatureParams::default();
        for &k in SignatureKind::ALL {
            for &f in &[110.0f32, 220.0, 660.0] {
                let buf = render_note(k, (f, 1.0), 44100.0, (2.0, 0.4), &base, 0x5107);
                let pk = peak(&buf);
                assert!(
                    pk > 0.02,
                    "{} at {} Hz was inaudible (peak {:.5})",
                    k.name(),
                    f,
                    pk
                );
            }
        }
    }

    /// Ceiling on the level *entering* the output clipper, at `level = 1.0`.
    ///
    /// `soft_clip` guarantees the ±1.5 contract on its own, so an output peak
    /// test proves nothing about gain staging - it passes just as happily on a
    /// kind that is 20 dB into the limiter. This is the number that says the
    /// clipper is the last line of defence rather than the sound.
    const MAX_INTERNAL_PEAK: f32 = 1.05;

    /// The gain-staging test the ±1.5 bound cannot be: is the closing
    /// `soft_clip` actually idle at `level = 1.0`?
    ///
    /// Held long enough for the resonator-bank and reverb kinds to reach steady
    /// state (they keep integrating for seconds - a 1 s render undermeasures
    /// Bowed Iron by 8 dB), and swept one macro at a time, because the loudest
    /// corner is *not* all-macros-at-1.0 for any of the kinds that compensate a
    /// control by its inverse.
    #[test]
    fn the_output_clipper_does_no_musical_work() {
        let sr = 44100.0f32;
        for &k in SignatureKind::ALL {
            for (label, p) in param_corners() {
                for &f in &[220.0f32, 1760.0] {
                    let ip = internal_peak(k, f, sr, 8.0, &p);
                    assert!(
                        ip <= MAX_INTERNAL_PEAK,
                        "{} runs {:.2} dB into the clipper at {} Hz with {} \
                         (internal peak {:.3} > {:.2})",
                        k.name(),
                        20.0 * (ip / MAX_INTERNAL_PEAK).log10(),
                        f,
                        label,
                        ip,
                        MAX_INTERNAL_PEAK
                    );
                }
            }
        }
    }

    /// The same ceiling, at the sample rates a host can actually run.
    ///
    /// Kept separate from the corner sweep so the two failures read differently:
    /// this one is "the kind got louder when the rate changed", which is a
    /// compensation bug, not a trim bug.
    #[test]
    fn level_does_not_follow_the_sample_rate() {
        for &k in SignatureKind::ALL {
            let mut levels = Vec::new();
            for &sr in &[44100.0f32, 48000.0, 96000.0, 192_000.0] {
                let ip = internal_peak(k, 220.0, sr, 8.0, &maxed());
                assert!(
                    ip <= MAX_INTERNAL_PEAK,
                    "{} internal peak {:.3} at sr {} exceeds {:.2}",
                    k.name(),
                    ip,
                    sr,
                    MAX_INTERNAL_PEAK
                );
                levels.push((sr, internal_tail_rms(k, 220.0, sr, 10.0, &maxed())));
            }
            // Only meaningful for kinds that are still sounding at 10 s; the
            // struck ones have decayed into the noise floor by then.
            let loud: Vec<_> = levels.iter().filter(|(_, r)| *r > 0.02).collect();
            if loud.len() < 2 {
                continue;
            }
            let lo = loud.iter().fold(f32::MAX, |a, (_, r)| a.min(*r));
            let hi = loud.iter().fold(0.0f32, |a, (_, r)| a.max(*r));
            let db = 20.0 * (hi / lo).log10();
            assert!(
                db <= 4.5,
                "{} steady level swings {:.1} dB across sample rates: {:?}",
                k.name(),
                db,
                loud
            );
        }
    }

    /// A stolen voice must not inherit the previous note's tail.
    ///
    /// Retriggered on a *silent* note, so anything that comes out is inherited
    /// energy rather than the new note. Long-tail kinds are the ones that would
    /// give it away, so the previous note is always the maxed version.
    #[test]
    fn reused_voice_inherits_no_tail() {
        let sr = 44100.0f32;
        for &prev in SignatureKind::ALL {
            let mut pp = maxed();
            pp.kind = prev;
            for &k in SignatureKind::ALL {
                let mut kp = maxed();
                kp.kind = k;
                let mut v = SignatureVoice::new(sr);
                let mut rng = Rng::new(9);
                v.note_on(220.0, 1.0, &pp, &mut rng);
                for _ in 0..(sr * 2.0) as usize {
                    v.render(&pp);
                }
                let mut r2 = Rng::new(77);
                v.note_on(330.0, 0.0, &kp, &mut r2);
                let stolen: Vec<f32> = (0..(sr * 0.2) as usize).map(|_| v.render(&kp)).collect();

                let mut w = SignatureVoice::new(sr);
                let mut r3 = Rng::new(77);
                w.note_on(330.0, 0.0, &kp, &mut r3);
                let fresh: Vec<f32> = (0..(sr * 0.2) as usize).map(|_| w.render(&kp)).collect();

                let (a, b) = (peak(&stolen), peak(&fresh));
                assert!(
                    a <= b * 1.35 + 0.004,
                    "{} stolen for {} starts at {:.4} against a fresh {:.4}: \
                     the previous note's tail survived note_on",
                    prev.name(),
                    k.name(),
                    a,
                    b
                );
            }
        }
    }

    /// Retirement is irreversible - `render` returns 0.0 forever afterwards -
    /// so it must never fire on a voice that is still making a sound. This is
    /// the invariant the debounce exists for.
    #[test]
    fn a_held_voice_never_retires_while_it_is_still_audible() {
        let sr = 44100.0f32;
        let win = (sr * 0.25) as usize;
        for &k in SignatureKind::ALL {
            for base in [SignatureParams::default(), maxed()] {
                let mut p = base.clone();
                p.kind = k;
                let mut v = SignatureVoice::new(sr);
                let mut rng = Rng::new(0x5EED);
                v.note_on(220.0, 1.0, &p, &mut rng);
                let mut buf = Vec::new();
                for _ in 0..(sr * 25.0) as usize {
                    buf.push(v.render(&p));
                    if !v.is_active() {
                        break;
                    }
                }
                if v.is_active() {
                    continue; // never retired while held
                }
                let a = buf.len().saturating_sub(win);
                let before = rms(&buf[a..]);
                assert!(
                    before < 1.0e-4,
                    "{} retired {:.1} s into a held note while still at {:.6} rms",
                    k.name(),
                    buf.len() as f32 / sr,
                    before
                );
            }
        }
    }

    #[test]
    fn every_kind_is_bounded_and_finite_at_both_rates() {
        let p = maxed();
        for &sr in &[44100.0f32, 96000.0] {
            for &k in SignatureKind::ALL {
                for &f in &[41.2f32, 440.0, 3520.0] {
                    // Long enough for the banks and reverbs to reach steady
                    // state, then released: the original 1 s hold never got
                    // near the level the sustaining kinds actually settle at.
                    let buf = render_note(k, (f, 1.0), sr, (12.0, 1.0), &p, 0xBEEF);
                    for (i, &x) in buf.iter().enumerate() {
                        assert!(
                            x.is_finite(),
                            "{} produced non-finite at {} Hz sr {} sample {}",
                            k.name(),
                            f,
                            sr,
                            i
                        );
                    }
                    let pk = peak(&buf);
                    assert!(
                        pk <= 1.5,
                        "{} exceeded bound at {} Hz sr {}: {:.3}",
                        k.name(),
                        f,
                        sr,
                        pk
                    );
                }
            }
        }
    }

    #[test]
    fn every_kind_goes_inactive_after_note_off() {
        let p = maxed();
        let sr = 44100.0f32;
        for &k in SignatureKind::ALL {
            let mut kp = p.clone();
            kp.kind = k;
            let mut v = SignatureVoice::new(sr);
            let mut rng = Rng::new(0x1234);
            v.note_on(220.0, 1.0, &kp, &mut rng);
            for _ in 0..(sr * 0.5) as usize {
                v.render(&kp);
            }
            v.note_off();
            let limit = (sr * MAX_INACTIVE_SECONDS) as usize;
            let mut n = 0usize;
            while v.is_active() && n < limit {
                v.render(&kp);
                n += 1;
            }
            assert!(
                !v.is_active(),
                "{} still active {:.1} s after note_off",
                k.name(),
                MAX_INACTIVE_SECONDS
            );
        }
    }

    /// Feature vector: a coarse RMS envelope plus a coarse log-spaced spectrum,
    /// each L2-normalised. Two kinds that were "the same idea with a different
    /// name" would land on nearly the same vector.
    fn signature_of(buf: &[f32], sr: f32) -> Vec<f32> {
        const SEGS: usize = 10;
        let mut env = vec![0.0f32; SEGS];
        let seg = (buf.len() / SEGS).max(1);
        for (s, e) in env.iter_mut().enumerate() {
            let a = s * seg;
            let b = ((s + 1) * seg).min(buf.len());
            if a >= b {
                continue;
            }
            let sum: f32 = buf[a..b].iter().map(|x| x * x).sum();
            *e = (sum / (b - a) as f32).sqrt().sqrt();
        }

        const N: usize = 8192;
        const EDGES: [f32; 9] = [
            30.0, 90.0, 220.0, 500.0, 1100.0, 2400.0, 5000.0, 9000.0, 20000.0,
        ];
        let mut bands = vec![0.0f32; EDGES.len() - 1];
        let mut windows = 0.0f32;
        let mut off = 0usize;
        while off + N <= buf.len() && windows < 4.0 {
            let mag = magnitude_spectrum(&buf[off..off + N]);
            for (k, &v) in mag.iter().enumerate() {
                let hz = k as f32 * sr / N as f32;
                for b in 0..bands.len() {
                    if hz >= EDGES[b] && hz < EDGES[b + 1] {
                        bands[b] += v;
                        break;
                    }
                }
            }
            windows += 1.0;
            off += N * 2;
        }

        let norm = |v: &mut Vec<f32>| {
            let n: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
            if n > 1e-12 {
                for x in v.iter_mut() {
                    *x /= n;
                }
            }
        };
        norm(&mut env);
        for b in bands.iter_mut() {
            *b = b.sqrt();
        }
        norm(&mut bands);
        env.extend_from_slice(&bands);

        // Temporal texture. Two kinds can share a spectrum and a gross envelope
        // and still be obviously different sounds - a smooth bloom versus a
        // stuttering weave, a sub versus a scrape. These three scalars carry
        // that difference: short-window amplitude flux, zero-crossing rate and
        // crest factor. Weighted, not normalised, so they add real distance.
        let win = (sr * 0.01) as usize;
        let mut rms = Vec::new();
        let mut i = 0;
        while i + win <= buf.len() {
            let s: f32 = buf[i..i + win].iter().map(|x| x * x).sum();
            rms.push((s / win as f32).sqrt());
            i += win;
        }
        let mean: f32 = if rms.is_empty() {
            0.0
        } else {
            rms.iter().sum::<f32>() / rms.len() as f32
        };
        let flux = if rms.len() > 1 && mean > 1e-9 {
            let d: f32 = rms.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
            (d / (rms.len() - 1) as f32 / mean).clamp(0.0, 2.0) * 0.5
        } else {
            0.0
        };
        let zc = buf
            .windows(2)
            .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
            .count() as f32
            / buf.len().max(1) as f32;
        let zcr = (zc * 12.0).min(1.0);
        let pk = peak(buf);
        let overall = {
            let s: f32 = buf.iter().map(|x| x * x).sum();
            (s / buf.len().max(1) as f32).sqrt()
        };
        let crest = if overall > 1e-9 {
            ((pk / overall - 1.0) / 15.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        env.push(flux * 0.8);
        env.push(zcr * 0.8);
        env.push(crest * 0.8);
        env
    }

    fn feature_distance(a: &[f32], b: &[f32]) -> f32 {
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| (x - y) * (x - y))
            .sum::<f32>()
            .sqrt()
    }

    /// Scale: identical renders score 0.0; the two unit-length halves plus the
    /// three weighted texture scalars put the theoretical maximum near 3.4.
    const MIN_DIST: f32 = 0.25;

    /// The presets a separation test is measured over. Each moves a different
    /// part of every kind's machinery, so two kinds built on genuinely
    /// different mechanisms have somewhere to diverge; a re-skin does not.
    fn probe_presets() -> Vec<(&'static str, SignatureParams)> {
        let mut out = vec![("default", SignatureParams::default())];
        let tweaks: [Preset; 6] = [
            ("dark", |p| p.tone = 0.1),
            ("bright", |p| p.tone = 0.9),
            ("wet", |p| {
                p.space = 0.95;
                p.shimmer = 0.95;
                p.resonance = 0.95;
            }),
            ("dry", |p| {
                p.space = 0.05;
                p.shimmer = 0.05;
                p.resonance = 0.05;
            }),
            ("still", |p| {
                p.motion = 0.05;
                p.drift = 0.05;
                p.grain = 0.05;
            }),
            ("busy", |p| {
                p.motion = 0.95;
                p.drift = 0.95;
                p.grain = 0.95;
            }),
        ];
        for (name, tweak) in tweaks {
            let mut p = SignatureParams::default();
            tweak(&mut p);
            out.push((name, p));
        }
        out
    }

    /// Feature vectors for every kind under every preset in [`probe_presets`].
    fn signature_grid(sr: f32) -> SignatureGrid {
        let presets = probe_presets();
        SignatureKind::ALL
            .iter()
            .map(|&k| {
                let row = presets
                    .iter()
                    .map(|(name, p)| {
                        let buf = render_note(k, (220.0, 1.0), sr, (1.5, 0.9), p, 0x2468);
                        (*name, signature_of(&buf, sr))
                    })
                    .collect();
                (k, row)
            })
            .collect()
    }

    #[test]
    #[ignore]
    fn probe_distinct() {
        let sr = 44100.0f32;
        let grid = signature_grid(sr);
        println!("--- within-kind spread (kind vs itself under another preset) ---");
        let mut within: Vec<(f32, &str, &str)> = Vec::new();
        for (k, row) in grid.iter() {
            let base = &row[0].1;
            let mut w = (0.0f32, "");
            for (name, v) in row.iter().skip(1) {
                let d = feature_distance(base, v);
                if d > w.0 {
                    w = (d, name);
                }
            }
            within.push((w.0, k.name(), w.1));
        }
        within.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        for (d, k, n) in within.iter() {
            println!("  {:.3}  {} vs its own '{}'", d, k, n);
        }

        println!("--- between-kind, min and max over presets (sorted by max) ---");
        let mut pairs: Vec<(f32, f32, &str, &str, &str)> = Vec::new();
        for i in 0..grid.len() {
            for j in (i + 1)..grid.len() {
                let mut lo = f32::MAX;
                let mut hi = (0.0f32, "");
                for pi in 0..grid[i].1.len() {
                    let d = feature_distance(&grid[i].1[pi].1, &grid[j].1[pi].1);
                    lo = lo.min(d);
                    if d > hi.0 {
                        hi = (d, grid[i].1[pi].0);
                    }
                }
                pairs.push((hi.0, lo, grid[i].0.name(), grid[j].0.name(), hi.1));
            }
        }
        pairs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for (hi, lo, a, b, at) in pairs.iter().take(20) {
            println!("  max={:.3} (@{}) min={:.3}   {} / {}", hi, at, lo, a, b);
        }
        println!("--- lowest min-over-presets ---");
        let mut bymin = pairs.clone();
        bymin.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        for (hi, lo, a, b, _) in bymin.iter().take(12) {
            println!("  min={:.3} max={:.3}   {} / {}", lo, hi, a, b);
        }
    }

    /// No preset may collapse two kinds together.
    const MIN_ANY_PRESET: f32 = 0.20;
    /// Somewhere in the parameter space, every pair must pull *this* far apart.
    const MIN_SEPARATION: f32 = 0.30;

    /// The test that actually discriminates - and the reason the single-preset
    /// floor in `kinds_are_distinct` does not, on its own, mean what it looks
    /// like it means.
    ///
    /// A `MIN_DIST` of 0.25 at one preset reads as "any kind that became a
    /// re-skin of another would drop well below it". Measured, that claim does
    /// not hold: the metric puts Loom 0.85 from *itself* with `motion`, `drift`
    /// and `grain` pulled down, and Bowed Iron 0.40 from itself - both further
    /// than the 0.32 that separates the closest genuinely different pair. The
    /// scale is dominated by preset settings, so an absolute floor at one
    /// preset cannot tell "a different kind" from "the same kind, turned down".
    ///
    /// What a re-skin *cannot* do is escape its twin: it is the same chain, so
    /// every macro moves both members of the pair the same way and the pair
    /// stays close wherever you go. So the discriminating statistic is the
    /// separation at its widest across the parameter space, and the floor for
    /// it is calibrated against real data rather than picked - the pairs
    /// currently sit at 0.32, 0.32, then a clean jump to 0.43.
    ///
    /// The two at the floor are the ones to look at first when cutting kinds:
    /// **Nave Inhale / Bowed Iron** (0.315) and **Pale Hymnal / Parallax**
    /// (0.321). Neither is a code duplicate - the mechanisms are genuinely
    /// different - but each pair is a slow swell and a struck-key bloom
    /// respectively, ending up in a big reverb, and the family does not need
    /// two of either.
    #[test]
    fn kinds_stay_distinct_across_the_parameter_space() {
        let grid = signature_grid(44100.0);
        for i in 0..grid.len() {
            for j in (i + 1)..grid.len() {
                let (a, b) = (grid[i].0.name(), grid[j].0.name());
                let mut widest = (0.0f32, "");
                for pi in 0..grid[i].1.len() {
                    let name = grid[i].1[pi].0;
                    let d = feature_distance(&grid[i].1[pi].1, &grid[j].1[pi].1);
                    assert!(
                        d >= MIN_ANY_PRESET,
                        "the '{}' preset collapses {} and {} together \
                         (distance {:.3} < {:.2})",
                        name,
                        a,
                        b,
                        d,
                        MIN_ANY_PRESET
                    );
                    if d > widest.0 {
                        widest = (d, name);
                    }
                }
                assert!(
                    widest.0 >= MIN_SEPARATION,
                    "{} and {} never get further apart than {:.3} (at '{}') \
                     anywhere in the parameter space: every macro moves them \
                     together, which is what a re-skin of one chain looks like",
                    a,
                    b,
                    widest.0,
                    widest.1
                );
            }
        }
    }

    #[test]
    fn kinds_are_distinct() {
        let sr = 44100.0f32;
        let base = SignatureParams::default();
        let sigs: Vec<(SignatureKind, Vec<f32>)> = SignatureKind::ALL
            .iter()
            .map(|&k| {
                let buf = render_note(k, (220.0, 1.0), sr, (1.5, 0.9), &base, 0x2468);
                (k, signature_of(&buf, sr))
            })
            .collect();

        // Clearly unrelated pairs land at 0.4-1.3; the closest pairs here sit
        // just under 0.30. That MIN_DIST is a *meaningful* floor rather than a
        // number chosen to make this pass is what
        // `the_distinctness_threshold_is_above_the_re_skin_band` establishes -
        // it measures how far the metric puts a kind from itself under a
        // radically different preset, which is the best available model of a
        // re-skinned duplicate, and requires that band to sit entirely below
        // MIN_DIST. Read the two tests together; neither is worth much alone.
        let mut worst = (f32::MAX, "", "");
        for i in 0..sigs.len() {
            for j in (i + 1)..sigs.len() {
                let d = feature_distance(&sigs[i].1, &sigs[j].1);
                if d < worst.0 {
                    worst = (d, sigs[i].0.name(), sigs[j].0.name());
                }
                assert!(
                    d >= MIN_DIST,
                    "{} and {} are too similar (distance {:.3} < {:.2})",
                    sigs[i].0.name(),
                    sigs[j].0.name(),
                    d,
                    MIN_DIST
                );
            }
        }
        assert!(
            worst.0 >= MIN_DIST,
            "closest pair {} / {}",
            worst.1,
            worst.2
        );
    }

    /// The bound must survive things a host can legitimately do: 192 kHz, the
    /// extremes of the pitch range, full output level, and automation lanes
    /// that have gone non-finite.
    #[test]
    fn hostile_inputs_stay_bounded() {
        let mut p = maxed();
        p.level = 2.0;
        let poison = SignatureParams {
            kind: SignatureKind::PaleHymnal,
            resonance: f32::NAN,
            shimmer: f32::INFINITY,
            space: -5.0,
            drift: f32::NEG_INFINITY,
            grain: 12.0,
            tone: f32::NAN,
            decay: -1.0,
            air: f32::INFINITY,
            motion: f32::NAN,
            attack: -0.5,
            level: f32::NAN,
        };
        for &k in SignatureKind::ALL {
            for &(sr, f, v) in &[
                (192_000.0f32, 20.0f32, 1.0f32),
                (192_000.0, 7900.0, 1.0),
                (44_100.0, 20.0, 1.0),
                (44_100.0, 7900.0, 0.0),
                (48_000.0, f32::NAN, f32::NAN),
            ] {
                for params in [&p, &poison] {
                    let buf = render_note(k, (f, v), sr, (0.35, 0.15), params, 0xDEAD);
                    for &x in buf.iter() {
                        assert!(
                            x.is_finite() && x.abs() <= 1.5,
                            "{} broke its bound at {} Hz sr {}: {}",
                            k.name(),
                            f,
                            sr,
                            x
                        );
                    }
                }
            }
        }
    }

    /// The tool for re-fitting a per-kind trim: prints, for every kind, its
    /// level at the default preset and its worst corner of the macro space,
    /// measured *before* the output clipper. Run it after changing any gain.
    #[test]
    #[ignore]
    fn probe_headroom() {
        let corners = param_corners();
        for &sr in &[44100.0f32, 192000.0] {
            println!("=== sr {} ===", sr);
            for &k in SignatureKind::ALL {
                let mut worst = (0.0f32, String::new());
                let mut deflt = 0.0f32;
                for (label, p) in corners.iter() {
                    for &f in &[220.0f32, 1760.0] {
                        let ip = internal_peak(k, f, sr, 8.0, p);
                        if label == "default" && f == 220.0 {
                            deflt = ip;
                        }
                        if ip > worst.0 {
                            worst = (ip, format!("{}@{}", label, f));
                        }
                    }
                }
                println!(
                    "{:>16} default={:.3}  worst={:.3} ({})",
                    k.name(),
                    deflt,
                    worst.0,
                    worst.1
                );
            }
        }
    }

    /// Diagnostic for the block-reset gap described in the module docs.
    ///
    /// `reused_voice_inherits_no_tail` asserts the part that matters for voice
    /// stealing - no *energy* survives `note_on`. This prints the part that
    /// does not hold: a re-used voice is not bit-identical to a fresh one,
    /// because `ShimmerReverb`, `TapeWowFlutter` and `CombDrift` do not rewind
    /// their internal `SineLfo` phases in `reset()`. Every kind that touches
    /// one of those blocks shows up here; Wound Mechanism is the largest
    /// (the tape wow phase is a pitch, not a nuance). Re-run this after
    /// resetting those phases in `character_fx` - it should print nothing.
    #[test]
    #[ignore]
    fn probe_block_reset_leak() {
        let sr = 44100.0f32;
        for &prev in SignatureKind::ALL {
            for &k in SignatureKind::ALL {
                let mut pp = maxed();
                pp.kind = prev;
                let kp = SignatureParams {
                    kind: k,
                    ..Default::default()
                };
                // voice that played `prev` loudly, then is stolen for `k`
                let mut v = SignatureVoice::new(sr);
                let mut rng = Rng::new(9);
                v.note_on(220.0, 1.0, &pp, &mut rng);
                for _ in 0..(sr * 1.0) as usize {
                    v.render(&pp);
                }
                let mut rng2 = Rng::new(77);
                v.note_on(330.0, 0.9, &kp, &mut rng2);
                let a: Vec<f32> = (0..(sr * 0.5) as usize).map(|_| v.render(&kp)).collect();

                let mut w = SignatureVoice::new(sr);
                let mut rng3 = Rng::new(77);
                w.note_on(330.0, 0.9, &kp, &mut rng3);
                let b: Vec<f32> = (0..(sr * 0.5) as usize).map(|_| w.render(&kp)).collect();

                let mut worst = 0.0f32;
                for i in 0..a.len() {
                    worst = worst.max((a[i] - b[i]).abs());
                }
                if worst > 1e-6 {
                    println!(
                        "STEAL LEAK {} -> {}: max diff {:.5}",
                        prev.name(),
                        k.name(),
                        worst
                    );
                }
            }
        }
        println!("steal probe done");
    }

    #[test]
    #[ignore]
    fn dump_diagnostics() {
        let sr = 44100.0f32;
        let base = SignatureParams::default();
        let mx = maxed();
        for &k in SignatureKind::ALL {
            let a = render_note(k, (110.0, 1.0), sr, (2.0, 0.4), &base, 0x5107);
            let b = render_note(k, (220.0, 1.0), sr, (2.0, 0.4), &base, 0x5107);
            let c = render_note(k, (660.0, 1.0), sr, (2.0, 0.4), &base, 0x5107);
            let d = render_note(k, (440.0, 1.0), sr, (1.0, 0.5), &mx, 0xBEEF);
            let mut kp = mx.clone();
            kp.kind = k;
            let mut vv = SignatureVoice::new(sr);
            let mut rng = Rng::new(0x1234);
            vv.note_on(220.0, 1.0, &kp, &mut rng);
            for _ in 0..(sr * 0.5) as usize {
                vv.render(&kp);
            }
            vv.note_off();
            let mut n = 0usize;
            while vv.is_active() && n < (sr * 20.0) as usize {
                vv.render(&kp);
                n += 1;
            }
            println!(
                "{:>16}  110={:.3} 220={:.3} 660={:.3}  maxed={:.3}  tail={:.2}s",
                k.name(),
                peak(&a),
                peak(&b),
                peak(&c),
                peak(&d),
                n as f32 / sr
            );
        }
        let sigs: Vec<(SignatureKind, Vec<f32>)> = SignatureKind::ALL
            .iter()
            .map(|&k| {
                let buf = render_note(k, (220.0, 1.0), sr, (1.5, 0.9), &base, 0x2468);
                (k, signature_of(&buf, sr))
            })
            .collect();
        let mut pairs: Vec<(f32, &str, &str)> = Vec::new();
        for i in 0..sigs.len() {
            for j in (i + 1)..sigs.len() {
                let d: f32 = sigs[i]
                    .1
                    .iter()
                    .zip(sigs[j].1.iter())
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum::<f32>()
                    .sqrt();
                pairs.push((d, sigs[i].0.name(), sigs[j].0.name()));
            }
        }
        pairs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for p in pairs.iter().take(14) {
            println!("closest: {:.3}  {} / {}", p.0, p.1, p.2);
        }
    }

    #[test]
    fn renders_are_reproducible_from_a_seed() {
        let p = SignatureParams::default();
        for &k in SignatureKind::ALL {
            let a = render_note(k, (330.0, 0.9), 48000.0, (0.6, 0.3), &p, 0xC0FFEE);
            let b = render_note(k, (330.0, 0.9), 48000.0, (0.6, 0.3), &p, 0xC0FFEE);
            assert_eq!(a.len(), b.len());
            for i in 0..a.len() {
                assert_eq!(
                    a[i].to_bits(),
                    b[i].to_bits(),
                    "{} diverged at sample {}",
                    k.name(),
                    i
                );
            }
        }
    }

    #[test]
    fn names_and_descriptions_are_present_and_unique() {
        assert_eq!(SignatureKind::ALL.len(), 16);
        for (i, &a) in SignatureKind::ALL.iter().enumerate() {
            assert!(!a.name().is_empty());
            assert!(
                a.description().len() > 20,
                "{} needs a description",
                a.name()
            );
            for &b in SignatureKind::ALL.iter().skip(i + 1) {
                assert_ne!(a.name(), b.name());
                assert_ne!(a.description(), b.description());
            }
        }
    }

    #[test]
    fn sample_rate_change_is_clean() {
        let p = SignatureParams::default();
        let mut v = SignatureVoice::new(44100.0);
        let mut rng = Rng::new(7);
        for &k in SignatureKind::ALL {
            let mut kp = p.clone();
            kp.kind = k;
            v.note_on(220.0, 1.0, &kp, &mut rng);
            for _ in 0..2000 {
                v.render(&kp);
            }
            v.set_sample_rate(96000.0);
            assert!(!v.is_active(), "set_sample_rate must retire the voice");
            v.note_on(220.0, 1.0, &kp, &mut rng);
            let mut buf = Vec::new();
            for _ in 0..4000 {
                buf.push(v.render(&kp));
            }
            assert!(peak(&buf) <= 1.5);
            v.set_sample_rate(44100.0);
        }
    }
}
