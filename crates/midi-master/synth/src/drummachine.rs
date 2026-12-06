//! Circuit-level models of the four classic Roland drum machines: TR-808,
//! TR-909, TR-707 and TR-606.
//!
//! These are not samples and not generic "drum synths". Each voice reproduces
//! the topology of the original circuit, because the topology *is* the sound:
//!
//! * **TR-808** (1980, fully analog). Every drum is a bridged-T network rung by
//!   a trigger pulse — i.e. a decaying sine — except the metals. The 808 has no
//!   noise generator for its cymbal/hi-hat section at all: it sums **six square
//!   oscillators** at mutually inharmonic frequencies
//!   (205.3, 369.6, 304.4, 522.7, 800.0, 540.0 Hz) and filters the result. That
//!   is why 808 hats read as metallic rather than hissy, and why the cowbell —
//!   just the 540 Hz and 800 Hz oscillators of that same bank — is a pitched
//!   clang rather than a noise.
//! * **TR-909** (1983, hybrid). The kick, snare and toms are analog with a much
//!   faster pitch envelope and a far more prominent noise/attack stage than the
//!   808. The hats and cymbals were 6-bit PCM at roughly 25 kHz; we cannot ship
//!   samples, so they are synthesised as dense detuned square banks plus
//!   band-passed noise pushed through a deliberate bit-crush /
//!   sample-rate-reduction stage that reproduces the gritty 6-bit character.
//! * **TR-707** (1985, fully PCM). Dry, thin, mid-focused, low-bitrate. Modelled
//!   as short decays, little low end and a heavy crush stage.
//! * **TR-606** (1981, analog). Thinner and more brittle than the 808: a short
//!   clicky kick with almost no sustain, a papery snare, harsh metals.
//!
//! The one Kind that is not a one-shot is [`DrumMachineKind::Sub808`]: the 808
//! kick with the decay-feedback pushed far past what the original panel allowed
//! and tuned to a musical pitch. That is the hip-hop/trap 808 bass, so it tracks
//! the played note across the keyboard, responds to note-off like a bass note,
//! and has its own glide and saturation controls.
//!
//! Everything is allocation-free after `new()`, so `render()` is safe on the
//! audio thread.

use crate::resonator::Biquad;
use crate::rng::Rng;
use core::f32::consts::TAU;

/// The six mutually-inharmonic square-oscillator frequencies of the TR-808
/// cymbal / hi-hat circuit, in Hz. Their lack of any common divisor is what
/// stops the bank from fusing into a pitch.
const METAL_808: [f32; 6] = [205.3, 369.6, 304.4, 522.7, 800.0, 540.0];

/// The TR-808 cowbell taps only the top two oscillators of the metal bank.
const COWBELL_808: [f32; 2] = [540.0, 800.0];

/// Reference pitch for unpitched Kinds: playing middle C gives the drum its
/// factory tuning.
const NEUTRAL_HZ: f32 = 261.6256;

const MAX_TONE: usize = 4;
const MAX_METAL: usize = 6;

/// Which drum of which machine a [`DrumMachineVoice`] is playing.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DrumMachineKind {
    // --- TR-808 ---
    #[default]
    Kick808,
    /// The 808 kick with a very long decay, tuned to the played note: the
    /// hip-hop / trap 808 bass. Sustained and fully playable.
    Sub808,
    Snare808,
    ClosedHat808,
    OpenHat808,
    Clap808,
    Cowbell808,
    Rimshot808,
    Clave808,
    Tom808,
    Conga808,
    Maraca808,
    Cymbal808,
    // --- TR-909 ---
    Kick909,
    Snare909,
    ClosedHat909,
    OpenHat909,
    Clap909,
    Rimshot909,
    Tom909,
    Crash909,
    Ride909,
    // --- TR-707 ---
    Kick707,
    Snare707,
    ClosedHat707,
    OpenHat707,
    Tom707,
    Cowbell707,
    Clap707,
    // --- TR-606 ---
    Kick606,
    Snare606,
    ClosedHat606,
    OpenHat606,
    Tom606,
    Cymbal606,
}

impl DrumMachineKind {
    /// Every Kind, grouped by machine and in front-panel order.
    pub const ALL: &'static [DrumMachineKind] = &[
        DrumMachineKind::Kick808,
        DrumMachineKind::Sub808,
        DrumMachineKind::Snare808,
        DrumMachineKind::ClosedHat808,
        DrumMachineKind::OpenHat808,
        DrumMachineKind::Clap808,
        DrumMachineKind::Cowbell808,
        DrumMachineKind::Rimshot808,
        DrumMachineKind::Clave808,
        DrumMachineKind::Tom808,
        DrumMachineKind::Conga808,
        DrumMachineKind::Maraca808,
        DrumMachineKind::Cymbal808,
        DrumMachineKind::Kick909,
        DrumMachineKind::Snare909,
        DrumMachineKind::ClosedHat909,
        DrumMachineKind::OpenHat909,
        DrumMachineKind::Clap909,
        DrumMachineKind::Rimshot909,
        DrumMachineKind::Tom909,
        DrumMachineKind::Crash909,
        DrumMachineKind::Ride909,
        DrumMachineKind::Kick707,
        DrumMachineKind::Snare707,
        DrumMachineKind::ClosedHat707,
        DrumMachineKind::OpenHat707,
        DrumMachineKind::Tom707,
        DrumMachineKind::Cowbell707,
        DrumMachineKind::Clap707,
        DrumMachineKind::Kick606,
        DrumMachineKind::Snare606,
        DrumMachineKind::ClosedHat606,
        DrumMachineKind::OpenHat606,
        DrumMachineKind::Tom606,
        DrumMachineKind::Cymbal606,
    ];

    /// Display name, e.g. `"Deep Analog Kick"` (plain words: no maker's model number as a name).
    pub fn name(&self) -> &'static str {
        use DrumMachineKind::*;
        match self {
            Kick808 => "Deep Analog Kick",
            Sub808 => "Deep Analog Sub",
            Snare808 => "Deep Analog Snare",
            ClosedHat808 => "Deep Analog Closed Hat",
            OpenHat808 => "Deep Analog Open Hat",
            Clap808 => "Deep Analog Clap",
            Cowbell808 => "Deep Analog Cowbell",
            Rimshot808 => "Deep Analog Rimshot",
            Clave808 => "Deep Analog Clave",
            Tom808 => "Deep Analog Tom",
            Conga808 => "Deep Analog Conga",
            Maraca808 => "Deep Analog Maraca",
            Cymbal808 => "Deep Analog Cymbal",
            Kick909 => "Punchy Analog Kick",
            Snare909 => "Punchy Analog Snare",
            ClosedHat909 => "Punchy Analog Closed Hat",
            OpenHat909 => "Punchy Analog Open Hat",
            Clap909 => "Punchy Analog Clap",
            Rimshot909 => "Punchy Analog Rimshot",
            Tom909 => "Punchy Analog Tom",
            Crash909 => "Punchy Analog Crash",
            Ride909 => "Punchy Analog Ride",
            Kick707 => "Early Digital Kick",
            Snare707 => "Early Digital Snare",
            ClosedHat707 => "Early Digital Closed Hat",
            OpenHat707 => "Early Digital Open Hat",
            Tom707 => "Early Digital Tom",
            Cowbell707 => "Early Digital Cowbell",
            Clap707 => "Early Digital Clap",
            Kick606 => "Small Analog Kick",
            Snare606 => "Small Analog Snare",
            ClosedHat606 => "Small Analog Closed Hat",
            OpenHat606 => "Small Analog Open Hat",
            Tom606 => "Small Analog Tom",
            Cymbal606 => "Small Analog Cymbal",
        }
    }

    /// The machine this drum belongs to, for grouping in a browser.
    pub fn machine(&self) -> &'static str {
        use DrumMachineKind::*;
        match self {
            Kick808 | Sub808 | Snare808 | ClosedHat808 | OpenHat808 | Clap808 | Cowbell808
            | Rimshot808 | Clave808 | Tom808 | Conga808 | Maraca808 | Cymbal808 => "Deep Analog",
            Kick909 | Snare909 | ClosedHat909 | OpenHat909 | Clap909 | Rimshot909 | Tom909
            | Crash909 | Ride909 => "Punchy Analog",
            Kick707 | Snare707 | ClosedHat707 | OpenHat707 | Tom707 | Cowbell707 | Clap707 => {
                "Early Digital"
            }
            Kick606 | Snare606 | ClosedHat606 | OpenHat606 | Tom606 | Cymbal606 => "Small Analog",
        }
    }

    /// `true` if the Kind follows `freq_hz` across the keyboard: the sub bass and
    /// the tuned membranes (toms, congas). Everything else treats `freq_hz` as a
    /// tuning offset around its fixed factory pitch.
    pub fn is_pitched(&self) -> bool {
        use DrumMachineKind::*;
        matches!(self, Sub808 | Tom808 | Conga808 | Tom909 | Tom707 | Tom606)
    }

    /// `true` for the one Kind that sustains and honours note-off.
    fn is_sustained(&self) -> bool {
        matches!(self, DrumMachineKind::Sub808)
    }

    /// `true` for the Kinds whose source is the square-oscillator bank rather
    /// than a bridged-T or a noise burst.
    ///
    /// That section gets a much narrower tuning span than the rest. Its output
    /// level is set by how far the oscillators sit *below* the high-pass that
    /// follows them, so transposing the bank several octaves slides its
    /// fundamentals into the passband and the hat gets ~17 dB louder — none of
    /// the real machines offer anything like that range on their metals.
    fn is_metal_bank(&self) -> bool {
        use DrumMachineKind::*;
        matches!(
            self,
            ClosedHat808
                | OpenHat808
                | Cowbell808
                | Cymbal808
                | ClosedHat909
                | OpenHat909
                | Crash909
                | Ride909
                | ClosedHat707
                | OpenHat707
                | Cowbell707
                | ClosedHat606
                | OpenHat606
                | Cymbal606
        )
    }

    /// Machine-authentic bit-crush amount before the user's offset. Analog
    /// machines are transparent; the 909's PCM metals and the whole 707 are not.
    fn base_crush(&self) -> f32 {
        use DrumMachineKind::*;
        match self {
            ClosedHat909 | OpenHat909 | Crash909 | Ride909 => 0.50,
            Clap909 => 0.28,
            Snare909 | Rimshot909 => 0.12,
            Kick707 | Snare707 | ClosedHat707 | OpenHat707 | Tom707 | Cowbell707 | Clap707 => 0.55,
            _ => 0.0,
        }
    }
}

/// Controls shared by every Kind. Not every control is meaningful for every
/// drum (a clave has no noise to balance), in which case it is simply inert.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DrumMachineParams {
    pub kind: DrumMachineKind,
    /// Pitch offset in semitones, -36..36.
    pub tune: f32,
    /// Decay scaling, 0..1. 0.5 is the factory decay; 1.0 is four times longer.
    pub decay: f32,
    /// Brightness, 0..1, scaling every filter corner by 0.5x..2x. 0.5 is stock.
    pub tone: f32,
    /// Noise-versus-tone balance on the snares and metals, 0..1. 0.5 is stock.
    pub snappy: f32,
    /// Attack transient / click level, 0..1.
    pub attack: f32,
    /// Saturation, 0..1. Modern 808 basses are heavily driven.
    pub drive: f32,
    /// Bit-crush offset, -1..1, added to the machine-authentic amount. 0 keeps
    /// the 909 metals and the 707 gritty and the analog machines clean;
    /// negative cleans them up, positive destroys them.
    pub bitcrush: f32,
    /// Pitch-drop depth at the attack, 0..1. Mainly for [`DrumMachineKind::Sub808`],
    /// where it is the "glide" that makes an 808 bass slide into the note.
    pub glide: f32,
    /// Output level, 0..1.
    pub level: f32,
}

impl Default for DrumMachineParams {
    fn default() -> Self {
        DrumMachineParams {
            kind: DrumMachineKind::Kick808,
            tune: 0.0,
            decay: 0.5,
            tone: 0.5,
            snappy: 0.5,
            attack: 0.5,
            drive: 0.0,
            bitcrush: 0.0,
            glide: 0.35,
            level: 1.0,
        }
    }
}

// ---------------------------------------------------------------------------
// Small building blocks
// ---------------------------------------------------------------------------

/// Exponential decay envelope — the discharge curve of the trigger circuit's
/// storage capacitor, which is what every one of these drums actually uses.
#[derive(Clone, Copy, Default)]
struct Decay {
    level: f32,
    coef: f32,
}

impl Decay {
    fn set(&mut self, t60: f32, sample_rate: f32) {
        self.coef = (-6.9078 / (t60.max(0.0002) * sample_rate.max(1000.0))).exp();
    }
    #[inline]
    fn trigger(&mut self, v: f32) {
        self.level = v;
    }
    #[inline]
    fn process(&mut self) -> f32 {
        let l = self.level;
        self.level *= self.coef;
        // Flush to zero. The short envelopes (a 3 ms click, a 4 ms pitch drop)
        // reach the denormal range in tens of milliseconds and then stay there
        // for the rest of the voice's life; denormal arithmetic on the audio
        // thread costs orders of magnitude more than normal arithmetic on x86
        // and shows up as dropouts, not as wrong output. `level` is never
        // negative here.
        if self.level < 1.0e-20 {
            self.level = 0.0;
        }
        l
    }
    fn reset(&mut self) {
        self.level = 0.0;
        self.coef = 0.0;
    }
}

/// Band-limited square. Keeps the hard edges that give the 808 metals their
/// bite while removing the worst of the foldover.
/// ⛔ Band-limited by a differentiated polynomial waveform (`crate::antialias`), never by a correction pulse at the
/// jump: the PolyBLEP that stood here is claimed by a live patent (the legal register's
/// patents row, 2026-12-05).
#[inline]
fn square(phase: f32, dt: f32) -> f32 {
    crate::antialias::square(phase, dt)
}

/// Sample-rate reduction plus word-length reduction — the 909's 6-bit / 25 kHz
/// PCM and the 707's low-rate ROM in one stage.
#[derive(Clone, Copy)]
struct BitCrush {
    phase: f32,
    step: f32,
    held: f32,
    q: f32,
    inv_q: f32,
    active: bool,
}

impl Default for BitCrush {
    fn default() -> Self {
        BitCrush {
            phase: 1.0,
            step: 1.0,
            held: 0.0,
            q: 32768.0,
            inv_q: 1.0 / 32768.0,
            active: false,
        }
    }
}

impl BitCrush {
    fn set(&mut self, amount: f32, sample_rate: f32) {
        let a = if amount.is_finite() { amount } else { 0.0 }.clamp(0.0, 1.0);
        self.active = a > 0.001;
        // One control trades word length against rate, as the ROM's own budget
        // did. 16 bits down to 3; the 0.5 factory setting of the 909 metals
        // lands on 8 bits and (below) 25 kHz.
        let bits = (16.0 - 16.0 * a).clamp(3.0, 16.0);
        self.q = (2.0f32).powf(bits - 1.0).clamp(4.0, 32768.0);
        self.inv_q = 1.0 / self.q;
        // Full rate down to 6 kHz. At a = 0.5 and 44.1 kHz this is 25.05 kHz,
        // which is the 909's actual hi-hat sample rate.
        let target = sample_rate * (1.0 - a) + 6000.0 * a;
        self.step = (target / sample_rate.max(1000.0)).clamp(0.02, 1.0);
        self.phase = 1.0;
        self.held = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        if !self.active {
            return x;
        }
        self.phase += self.step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.held = (x * self.q).round() * self.inv_q;
        }
        self.held
    }

    fn reset(&mut self) {
        self.phase = 1.0;
        self.held = 0.0;
    }
}

/// Knee of the output stage: below this the voice is bit-transparent. Every
/// Kind peaks below this at its factory settings, so the saturator only ever
/// touches signal the panel has been pushed into.
const OUT_KNEE: f32 = 0.95;
/// Asymptote of the output stage. Deliberately below [`OUT_CEIL_HARD`] so the
/// hard clamp in `render` is a NaN guard that never fires on real signal.
const OUT_CEIL: f32 = 1.35;
/// Absolute guard rail.
const OUT_CEIL_HARD: f32 = 1.5;

// If these ever cross, the clamp stops being a guard rail and silently becomes
// the limiter, and every "stays bounded" test in this file goes vacuous.
const _: () = assert!(OUT_KNEE < OUT_CEIL && OUT_CEIL < OUT_CEIL_HARD);

/// Output-stage saturation. A six-oscillator bank has a crest factor of about
/// `sqrt(6)`, so even a correctly levelled hi-hat throws transients well past
/// the RMS the gain was set for. The real machines' output amps round those
/// off; a hard clamp squares them into broadband fizz instead. Transparent
/// below [`OUT_KNEE`], C1-continuous at the knee, asymptotic to [`OUT_CEIL`].
#[inline]
fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a <= OUT_KNEE {
        return x;
    }
    let room = OUT_CEIL - OUT_KNEE;
    let over = a - OUT_KNEE;
    let y = OUT_KNEE + room * over / (over + room);
    if x < 0.0 {
        -y
    } else {
        y
    }
}

/// One-pole DC blocker. The pitch envelopes and the crush stage both leave
/// offsets behind, and a sub bass with DC on it eats headroom.
#[derive(Clone, Copy, Default)]
struct DcBlock {
    x1: f32,
    y1: f32,
}

impl DcBlock {
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + 0.9995 * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

// ---------------------------------------------------------------------------
// Voice
// ---------------------------------------------------------------------------

/// A single drum-machine voice. One-shot for almost every Kind: `note_on`
/// triggers it and it runs to completion, `note_off` is ignored so a short MIDI
/// note cannot truncate the tail.
///
/// **Hi-hat choke group.** The real machines share one output stage between the
/// closed and open hat, so a closed hat cuts a ringing open hat. `note_off` will
/// not do this (it must not truncate one-shots); instead the caller keeps track
/// of which voice is playing an open hat and calls [`DrumMachineVoice::choke`]
/// on it when it triggers a closed hat of the same machine. `choke` applies a
/// 5 ms release rather than a hard stop, so there is no click.
pub struct DrumMachineVoice {
    sr: f32,
    rng: Rng,
    active: bool,
    sample: u64,
    max_samples: u64,
    silent_for: u32,

    // Tonal (bridged-T) partials.
    n_tone: usize,
    tone_ph: [f32; MAX_TONE],
    tone_f: [f32; MAX_TONE],
    tone_amp: [f32; MAX_TONE],
    tone_bend: [f32; MAX_TONE],
    tone_env: [Decay; MAX_TONE],
    pitch_env: Decay,
    /// Pitch multiplier from the producer's wheel. 1.0 is unbent.
    ///
    /// ⚠ **`wheel_bend`, not `bend`.** `tone_bend` above is the circuit's own
    /// pitch-drop envelope — the thing that makes a 909 kick a kick. This is
    /// the producer's hand, and an 808 sub bent by hand is a trap staple.
    ///
    /// ⚠ **Tones only.** The noise band and the filters are the circuit, and a
    /// bent 808 does not move its own hat.
    wheel_bend: f32,

    // Noise channel (snare snappy, claps, maracas).
    noise_amp: f32,
    noise_env: Decay,
    tail_env: Decay,
    tail_amp: f32,
    noise_bp: Biquad,
    noise_hp: Biquad,

    // Clap retrigger scheduler.
    clap_left: u32,
    clap_next: u64,
    clap_step: u64,

    // Metal bank (six squares).
    n_metal: usize,
    metal_ph: [f32; MAX_METAL],
    metal_dt: [f32; MAX_METAL],
    metal_amp: f32,
    metal_norm: f32,
    metal_noise: f32,
    metal_env: Decay,
    metal_env2: Decay,
    metal_env2_amt: f32,
    metal_hp: Biquad,
    metal_hp2: Biquad,
    metal_peak: Biquad,
    metal_lp: Biquad,

    // Attack transient.
    click_amp: f32,
    click_env: Decay,
    click_hp: Biquad,

    // Output stage.
    gain: f32,
    drive_g: f32,
    drive_comp: f32,
    /// Smoothed `level`. It is the only per-sample parameter, and it multiplies
    /// the whole voice, so taking it raw turns a block-rate automation step
    /// into a full-scale discontinuity — an audible click on every move.
    level_z: f32,
    level_coef: f32,
    crush: BitCrush,
    dc: DcBlock,

    // Sustained-Kind (Sub808) gate.
    sustained: bool,
    released: bool,
    rel: f32,
    rel_coef: f32,
}

impl DrumMachineVoice {
    pub fn new(sample_rate: f32) -> Self {
        let mut v = DrumMachineVoice {
            sr: sample_rate.clamp(8000.0, 384_000.0),
            rng: Rng::new(0x808),
            active: false,
            sample: 0,
            max_samples: 0,
            silent_for: 0,
            n_tone: 0,
            tone_ph: [0.0; MAX_TONE],
            tone_f: [100.0; MAX_TONE],
            tone_amp: [0.0; MAX_TONE],
            tone_bend: [0.0; MAX_TONE],
            wheel_bend: 1.0,
            tone_env: [Decay::default(); MAX_TONE],
            pitch_env: Decay::default(),
            noise_amp: 0.0,
            noise_env: Decay::default(),
            tail_env: Decay::default(),
            tail_amp: 0.0,
            noise_bp: Biquad::default(),
            noise_hp: Biquad::default(),
            clap_left: 0,
            clap_next: 0,
            clap_step: 0,
            n_metal: 0,
            metal_ph: [0.0; MAX_METAL],
            metal_dt: [0.0; MAX_METAL],
            metal_amp: 0.0,
            metal_norm: 0.4,
            metal_noise: 0.0,
            metal_env: Decay::default(),
            metal_env2: Decay::default(),
            metal_env2_amt: 0.0,
            metal_hp: Biquad::default(),
            metal_hp2: Biquad::default(),
            metal_peak: Biquad::default(),
            metal_lp: Biquad::default(),
            click_amp: 0.0,
            click_env: Decay::default(),
            click_hp: Biquad::default(),
            gain: 1.0,
            drive_g: 1.0,
            drive_comp: 1.0,
            level_z: 1.0,
            level_coef: 1.0,
            crush: BitCrush::default(),
            dc: DcBlock::default(),
            sustained: false,
            released: false,
            rel: 1.0,
            rel_coef: 0.0,
        };
        v.reset();
        v
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.clamp(8000.0, 384_000.0);
        self.reset();
    }

    /// Silence the voice immediately and drop all filter state.
    pub fn reset(&mut self) {
        self.active = false;
        self.sample = 0;
        self.silent_for = 0;
        self.n_tone = 0;
        self.wheel_bend = 1.0;
        self.n_metal = 0;
        self.noise_amp = 0.0;
        self.metal_amp = 0.0;
        self.click_amp = 0.0;
        self.tail_amp = 0.0;
        self.metal_noise = 0.0;
        self.metal_env2_amt = 0.0;
        self.clap_left = 0;
        self.clap_next = 0;
        self.clap_step = 0;
        self.sustained = false;
        self.released = false;
        self.rel = 1.0;
        self.rel_coef = 0.0;
        self.pitch_env.reset();
        self.noise_env.reset();
        self.tail_env.reset();
        self.metal_env.reset();
        self.metal_env2.reset();
        self.click_env.reset();
        for i in 0..MAX_TONE {
            self.tone_env[i].reset();
            self.tone_ph[i] = 0.0;
            self.tone_amp[i] = 0.0;
            self.tone_bend[i] = 0.0;
        }
        for i in 0..MAX_METAL {
            self.metal_ph[i] = 0.0;
            self.metal_dt[i] = 0.0;
        }
        self.noise_bp.reset();
        self.noise_hp.reset();
        self.metal_hp.reset();
        self.metal_hp2.reset();
        self.metal_peak.reset();
        self.metal_lp.reset();
        self.click_hp.reset();
        self.crush.reset();
        self.dc.reset();
    }

    /// `true` until the voice has decayed to silence.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Ignored by the one-shot Kinds so a short MIDI note cannot truncate a
    /// tail. [`DrumMachineKind::Sub808`] treats it as a real note-off.
    pub fn note_off(&mut self) {
        if self.sustained && !self.released {
            self.released = true;
            self.rel_coef = (-6.9078 / (0.14 * self.sr)).exp();
        }
    }

    /// Fast (5 ms) release, for the closed-hat-chokes-open-hat behaviour of the
    /// real machines. See the type-level docs.
    ///
    /// A choke always wins: a voice already coasting on the slower note-off
    /// release still gets cut to 5 ms, because on the hardware the closed hat
    /// grounds the shared output stage regardless of what it was doing.
    pub fn choke(&mut self) {
        let coef = (-6.9078 / (0.005 * self.sr)).exp();
        self.rel_coef = if self.released {
            self.rel_coef.min(coef)
        } else {
            coef
        };
        self.released = true;
    }

    /// Trigger the drum. Fully re-initialises state, so stealing this voice
    /// never leaks the previous hit.
    pub fn note_on(&mut self, freq_hz: f32, velocity: f32, p: &DrumMachineParams, rng: &mut Rng) {
        self.reset();
        // Own RNG so render() needs no external source on the audio thread.
        self.rng = Rng::new(rng.next_u64() ^ 0x808_909);
        self.active = true;
        self.sustained = p.kind.is_sustained();
        self.max_samples = (self.sr * 18.0) as u64;

        // `f32::clamp` propagates NaN, so a non-finite automation value would
        // otherwise reach a filter coefficient and take the whole voice with
        // it. Sanitise on the way in rather than relying on the guard in
        // `render` to notice afterwards.
        #[inline]
        fn fin(x: f32, fallback: f32) -> f32 {
            if x.is_finite() {
                x
            } else {
                fallback
            }
        }

        let vel = fin(velocity, 1.0).clamp(0.0, 1.0);
        let tune = (2.0f32).powf(fin(p.tune, 0.0).clamp(-36.0, 36.0) / 12.0);
        let f_in = if freq_hz.is_finite() {
            freq_hz.clamp(8.0, 12000.0)
        } else {
            NEUTRAL_HZ
        };
        // Pitched Kinds follow the keyboard; unpitched Kinds use the note only
        // as a tuning offset around the factory pitch, clamped to an octave
        // either side so a drum-map trigger stays usable.
        let (f0, ratio) = if p.kind.is_pitched() {
            (f_in * tune, 1.0)
        } else {
            // The metal bank keeps a +/-2 octave span (see `is_metal_bank`);
            // everything else gets the full +/-3 octaves of the TUNE knob.
            let span = if p.kind.is_metal_bank() { 4.0 } else { 8.0 };
            let r = (f_in / NEUTRAL_HZ).clamp(0.5, 2.0) * tune;
            (0.0, r.clamp(1.0 / span, span))
        };

        let d = (4.0f32).powf(fin(p.decay, 0.5).clamp(0.0, 1.0) * 2.0 - 1.0); // 0.25 .. 4
        let t = (4.0f32).powf(fin(p.tone, 0.5).clamp(0.0, 1.0) - 0.5); // 0.5 .. 2
        let sn = fin(p.snappy, 0.5).clamp(0.0, 1.0);
        let ns = 0.4 + 1.2 * sn; // noise weight, 1.0 at centre
        let ts = 1.6 - 1.2 * sn; // tone weight, 1.0 at centre
        let atk = fin(p.attack, 0.5).clamp(0.0, 1.0) * 2.0; // 1.0 at centre
        let glide = fin(p.glide, 0.35).clamp(0.0, 1.0);

        self.configure(p.kind, f0, ratio, d, t, ns, ts, atk, glide);

        // Output stage.
        let drive = fin(p.drive, 0.0)
            .clamp(0.0, 1.0)
            .max(self.kind_drive(p.kind));
        self.drive_g = 1.0 + 14.0 * drive * drive;
        self.drive_comp = (1.0 / self.drive_g).powf(0.32);
        self.crush.set(
            p.kind.base_crush() + fin(p.bitcrush, 0.0).clamp(-1.0, 1.0),
            self.sr,
        );
        // Start the level smoother where the fader already is, so a trigger is
        // never a fade-in.
        self.level_z = fin(p.level, 1.0).clamp(0.0, 1.0);
        self.level_coef = 1.0 - (-1.0 / (0.005 * self.sr)).exp();
        self.gain *= 0.35 + 0.65 * vel;
        if !self.gain.is_finite() {
            self.gain = 0.0;
        }
    }

    /// Baseline saturation baked into a Kind: the 909 kick clips its own output
    /// stage, and a modern 808 bass is expected to arrive already driven.
    fn kind_drive(&self, kind: DrumMachineKind) -> f32 {
        match kind {
            DrumMachineKind::Sub808 => 0.22,
            DrumMachineKind::Kick909 => 0.18,
            _ => 0.0,
        }
    }

    // -- configuration helpers -------------------------------------------

    /// Add one bridged-T partial: a sine at `f` that bends up by `bend` (as a
    /// fraction of `f`) under the shared pitch envelope.
    fn tone(&mut self, f: f32, amp: f32, bend: f32, t60: f32) {
        let i = self.n_tone;
        if i >= MAX_TONE {
            return;
        }
        self.tone_f[i] = f.clamp(4.0, self.sr * 0.45);
        self.tone_amp[i] = amp;
        self.tone_bend[i] = bend.max(0.0);
        self.tone_env[i].set(t60, self.sr);
        self.tone_env[i].trigger(1.0);
        self.tone_ph[i] = 0.0;
        self.n_tone += 1;
    }

    /// Bend every tone circuit to `ratio` x its pitch.
    pub fn set_bend(&mut self, ratio: f32) {
        if ratio.is_finite() && ratio > 0.0 {
            self.wheel_bend = ratio;
        }
    }

    fn pitch_drop(&mut self, t60: f32) {
        self.pitch_env.set(t60, self.sr);
        self.pitch_env.trigger(1.0);
    }

    fn noise(&mut self, bp: f32, q: f32, hp: f32, amp: f32, t60: f32) {
        self.noise_bp
            .bandpass(bp.clamp(20.0, self.sr * 0.45), q, self.sr);
        self.noise_hp
            .highpass(hp.clamp(20.0, self.sr * 0.45), 0.707, self.sr);
        self.noise_amp = amp;
        self.noise_env.set(t60, self.sr);
        self.noise_env.trigger(1.0);
    }

    /// Three band-passed noise bursts ~10 ms apart followed by a longer
    /// reverberant tail. The multi-tap retrigger is the whole reason a clap
    /// reads as hands and not as a snare.
    #[allow(clippy::too_many_arguments)]
    fn clap(
        &mut self,
        bp: f32,
        q: f32,
        hp: f32,
        amp: f32,
        spacing_ms: f32,
        tap_t60: f32,
        tail_t60: f32,
    ) {
        self.noise(bp, q, hp, amp, tap_t60);
        self.tail_env.set(tail_t60, self.sr);
        self.tail_amp = 0.85;
        self.clap_left = 3;
        self.clap_next = 0;
        self.clap_step = ((spacing_ms * 0.001 * self.sr) as u64).max(1);
    }

    /// The square-oscillator metal bank. `scale` transposes the whole 808 set,
    /// which is how the other machines' brighter metals are derived here.
    #[allow(clippy::too_many_arguments)]
    fn metal(
        &mut self,
        freqs: &[f32],
        scale: f32,
        amp: f32,
        hp: f32,
        peak_f: f32,
        peak_q: f32,
        peak_db: f32,
        lp: f32,
        noise_mix: f32,
        fast: f32,
        slow: f32,
        slow_amt: f32,
    ) {
        let n = freqs.len().min(MAX_METAL);
        self.n_metal = n;
        let nyq = self.sr * 0.45;
        // Transpose the bank *as a unit*. Clamping each oscillator to Nyquist
        // individually would pile several of them onto the same frequency,
        // where they stop being mutually inharmonic, phase-lock, and the sum
        // jumps from ~sqrt(n) to n — a +8 dB step that hard-clipped the output
        // at extreme TUNE settings.
        let top = (self.sr * 0.36).min(16_000.0);
        let f_top = freqs.iter().take(n).fold(1.0f32, |m, &f| m.max(f.abs()));
        let s = if scale.is_finite() {
            scale.min(top / f_top).max(1.0e-3)
        } else {
            1.0
        };
        for (i, &base) in freqs.iter().take(n).enumerate() {
            let f = (base * s).clamp(4.0, top);
            self.metal_dt[i] = (f / self.sr).clamp(1e-5, 0.45);
            // Stagger the start phases: the real bank's oscillators are free-
            // running and never phase-aligned at trigger time.
            self.metal_ph[i] = self.rng.next_f32();
        }
        self.metal_norm = 1.0 / (n as f32).sqrt();
        // The two-stage envelope sums, so normalise or the open hats and
        // cymbals arrive louder than the closed hats built from the same bank.
        self.metal_amp = amp / (1.0 + slow_amt.max(0.0));
        self.metal_noise = noise_mix.clamp(0.0, 1.0);
        self.metal_hp.highpass(hp.clamp(20.0, nyq), 0.707, self.sr);
        self.metal_hp2.highpass(hp.clamp(20.0, nyq), 0.707, self.sr);
        self.metal_peak
            .peaking(peak_f.clamp(20.0, nyq), peak_q, peak_db, self.sr);
        self.metal_lp.lowpass(lp.clamp(200.0, nyq), 0.707, self.sr);
        self.metal_env.set(fast, self.sr);
        self.metal_env.trigger(1.0);
        if slow_amt > 0.0 {
            self.metal_env2.set(slow, self.sr);
            self.metal_env2.trigger(1.0);
            self.metal_env2_amt = slow_amt;
        }
    }

    fn click(&mut self, amp: f32, t60: f32, hp: f32) {
        self.click_amp = amp;
        self.click_env.set(t60, self.sr);
        self.click_env.trigger(1.0);
        self.click_hp
            .highpass(hp.clamp(50.0, self.sr * 0.45), 0.707, self.sr);
    }

    /// Per-Kind circuit description. Frequencies and times are the factory
    /// values; `d`/`t`/`ns`/`ts`/`atk` are the panel scalings, all 1.0 at centre.
    #[allow(clippy::too_many_arguments)]
    fn configure(
        &mut self,
        kind: DrumMachineKind,
        f0: f32,
        r: f32,
        d: f32,
        t: f32,
        ns: f32,
        ts: f32,
        atk: f32,
        glide: f32,
    ) {
        use DrumMachineKind::*;
        match kind {
            // ---------------- TR-808 ----------------
            // The bridged-T rings as a near-pure sine; the decay knob raises the
            // feedback until the tail lasts far longer than any real kick drum.
            Kick808 => {
                self.tone(52.0 * r, 1.0, 0.62, 1.15 * d);
                self.pitch_drop(0.022);
                self.click(0.22 * atk, 0.004, 1800.0 * t);
                self.gain = 0.94;
            }
            // Same circuit, decay pushed far past the panel range and tuned to
            // the played note: the trap 808 bass.
            Sub808 => {
                self.tone(f0, 1.0, 0.9 * glide, 1.6 * d);
                self.pitch_drop(0.018 + 0.13 * glide);
                self.click(0.05 * atk, 0.003, 1400.0 * t);
                self.gain = 1.04;
                self.max_samples = (self.sr * 24.0) as u64;
            }
            // Two bridged-T oscillators near 180 Hz and 330 Hz for the shell,
            // plus the separate noise burst the SNAPPY control mixes in.
            Snare808 => {
                self.tone(180.0 * r, 0.75 * ts, 0.12, 0.13 * d);
                self.tone(330.0 * r, 0.5 * ts, 0.12, 0.10 * d);
                self.pitch_drop(0.012);
                self.noise(3200.0 * t, 0.55, 900.0 * t, 0.85 * ns, 0.19 * d);
                self.gain = 0.55;
            }
            // No noise generator anywhere in the 808 metal section: six squares.
            // ⛔⛔ **THE HATS ALL STOPPED THREE TO FIVE TIMES TOO SOON.** Every
            // closed hat read a t20 of 20-30 ms and every open hat 80-160. A
            // drum machine's hat has to be measured against drum machines' hats,
            // not acoustic ones.
            //
            // ⛔⛔ **MEASURED ON E-GMD** (2026-12-05; the legal register's
            // *tuning constants* flag: these were first matched to one-shots
            // from purchased sample packs, which the owner's rules forbid in any
            // statistic). E-GMD (CC BY 4.0, credited) renders human performances
            // on an `808 Simple` and a `909 Simple` kit; cut by their MIDI
            // (`freally-extract`'s `tests/reference_drums.rs`), their closed
            // hats fall 20 dB in **60-70 ms** (52 hats) and their open hats in
            // **330 ms to past 600** (read above 6 kHz, six hats: players
            // almost never leave an open hat alone). Every machine's hats here
            // are set into that range (`tests/reference_drum_machine.rs`: closed
            // 60-70, open 320-360); E-GMD has no 707 or 606 kit, so theirs take
            // the same class's range.
            //
            // ⚠ **And that is what the `bright = 0` reading was.** The bench
            // reports a centroid at 400 ms; a hat that has stopped by 30 ms has
            // nothing there, so the number came back zero and I first called it
            // a measurement artefact. It was not. It was the symptom.
            ClosedHat808 => {
                self.metal(
                    &METAL_808,
                    r,
                    2.5,
                    6800.0 * t,
                    10500.0 * t,
                    1.0,
                    6.0,
                    19000.0,
                    0.0,
                    0.175 * d,
                    0.0,
                    0.0,
                );
                self.gain = 0.41;
            }
            OpenHat808 => {
                self.metal(
                    &METAL_808,
                    r,
                    1.75,
                    6500.0 * t,
                    10000.0 * t,
                    1.0,
                    6.0,
                    19000.0,
                    0.0,
                    0.09,
                    1.6 * d,
                    0.75,
                );
                self.gain = 0.53;
            }
            Clap808 => {
                self.clap(1250.0 * t, 0.8, 700.0 * t, 1.5, 10.0, 0.009, 0.30 * d);
                self.gain = 0.93;
            }
            // Only the 540 Hz and 800 Hz oscillators of the metal bank.
            Cowbell808 => {
                self.metal(
                    &COWBELL_808,
                    r,
                    0.32,
                    200.0,
                    2450.0 * t,
                    0.9,
                    8.0,
                    5200.0 * t,
                    0.0,
                    0.36 * d,
                    0.0,
                    0.0,
                );
                self.gain = 0.82;
            }
            Rimshot808 => {
                self.tone(1720.0 * r, 0.8, 0.05, 0.028 * d);
                self.pitch_drop(0.004);
                self.noise(2400.0 * t, 0.7, 1200.0 * t, 0.5, 0.006);
                self.gain = 0.95;
            }
            Clave808 => {
                self.tone(2500.0 * r, 0.95, 0.0, 0.05 * d);
                self.gain = 0.88;
            }
            Tom808 => {
                self.tone(f0, 1.0, 0.35, 0.55 * d);
                self.pitch_drop(0.09);
                self.noise(2200.0 * t, 0.7, 900.0, 0.10 * ns, 0.02);
                self.gain = 0.88;
            }
            Conga808 => {
                self.tone(f0, 1.0, 0.20, 0.32 * d);
                self.pitch_drop(0.045);
                self.gain = 0.90;
            }
            Maraca808 => {
                self.noise(7000.0 * t, 0.5, 5000.0 * t, 1.6, 0.035 * d);
                self.gain = 0.79;
            }
            Cymbal808 => {
                self.metal(
                    &METAL_808,
                    r,
                    1.1,
                    3200.0 * t,
                    8000.0 * t,
                    0.7,
                    5.0,
                    19000.0,
                    0.0,
                    0.35,
                    1.8 * d,
                    0.85,
                );
                self.gain = 0.57;
            }

            // ---------------- TR-909 ----------------
            // Far faster pitch envelope than the 808 and a pronounced click:
            // punch instead of ring.
            Kick909 => {
                self.tone(55.0 * r, 1.0, 1.45, 0.40 * d);
                self.pitch_drop(0.014);
                self.click(0.55 * atk, 0.0035, 2600.0 * t);
                self.gain = 1.13;
            }
            // Same two-oscillator shell as the 808 but the noise dominates.
            Snare909 => {
                self.tone(185.0 * r, 0.5 * ts, 0.18, 0.10 * d);
                self.tone(330.0 * r, 0.35 * ts, 0.18, 0.08 * d);
                self.pitch_drop(0.009);
                self.noise(4200.0 * t, 0.42, 1400.0 * t, 1.3 * ns, 0.22 * d);
                self.gain = 0.45;
            }
            // 6-bit PCM stand-in: detuned square bank plus band-passed noise,
            // then the crush stage supplies the grit.
            ClosedHat909 => {
                self.metal(
                    &METAL_808,
                    1.28 * r,
                    2.4,
                    7500.0 * t,
                    11000.0 * t,
                    0.9,
                    5.0,
                    19000.0,
                    0.30 * ns,
                    0.165 * d,
                    0.0,
                    0.0,
                );
                self.gain = 0.92;
            }
            OpenHat909 => {
                self.metal(
                    &METAL_808,
                    1.28 * r,
                    2.4,
                    7000.0 * t,
                    11000.0 * t,
                    0.9,
                    5.0,
                    19000.0,
                    0.30 * ns,
                    0.12,
                    1.55 * d,
                    0.75,
                );
                self.gain = 0.80;
            }
            Clap909 => {
                self.clap(1700.0 * t, 0.9, 900.0 * t, 1.5, 8.0, 0.007, 0.20 * d);
                self.gain = 0.79;
            }
            Rimshot909 => {
                self.tone(330.0 * r, 0.8, 0.10, 0.035 * d);
                self.pitch_drop(0.004);
                self.noise(2600.0 * t, 0.6, 1500.0 * t, 0.7, 0.018);
                self.gain = 0.89;
            }
            Tom909 => {
                self.tone(f0, 1.0, 0.5, 0.45 * d);
                self.pitch_drop(0.055);
                self.noise(2600.0 * t, 0.6, 1000.0, 0.14 * ns, 0.05 * d);
                self.gain = 0.84;
            }
            Crash909 => {
                self.metal(
                    &METAL_808,
                    1.9 * r,
                    0.95,
                    3500.0 * t,
                    9000.0 * t,
                    0.6,
                    5.0,
                    19000.0,
                    0.5 * ns,
                    0.30,
                    2.4 * d,
                    0.9,
                );
                self.gain = 0.90;
            }
            Ride909 => {
                self.metal(
                    &METAL_808,
                    1.55 * r,
                    1.8,
                    5000.0 * t,
                    6500.0 * t,
                    1.4,
                    8.0,
                    19000.0,
                    0.18 * ns,
                    0.20,
                    1.6 * d,
                    0.55,
                );
                self.gain = 0.68;
            }

            // ---------------- TR-707 ----------------
            // Dry, thin and mid-focused; the crush stage does the rest.
            Kick707 => {
                self.tone(58.0 * r, 1.0, 0.85, 0.24 * d);
                self.pitch_drop(0.016);
                self.click(0.35 * atk, 0.003, 2400.0 * t);
                self.gain = 0.99;
            }
            Snare707 => {
                self.tone(250.0 * r, 0.45 * ts, 0.14, 0.07 * d);
                self.pitch_drop(0.008);
                self.noise(2600.0 * t, 0.5, 1300.0 * t, 1.1 * ns, 0.13 * d);
                self.gain = 0.73;
            }
            ClosedHat707 => {
                self.metal(
                    &METAL_808,
                    1.4 * r,
                    2.0,
                    8000.0 * t,
                    11500.0 * t,
                    0.9,
                    5.0,
                    19000.0,
                    0.45 * ns,
                    0.19 * d,
                    0.0,
                    0.0,
                );
                self.gain = 1.10;
            }
            OpenHat707 => {
                self.metal(
                    &METAL_808,
                    1.4 * r,
                    2.0,
                    7600.0 * t,
                    11500.0 * t,
                    0.9,
                    5.0,
                    19000.0,
                    0.45 * ns,
                    0.10,
                    1.25 * d,
                    0.7,
                );
                self.gain = 0.74;
            }
            Tom707 => {
                self.tone(f0, 1.0, 0.30, 0.30 * d);
                self.pitch_drop(0.04);
                self.noise(3000.0 * t, 0.6, 1200.0, 0.12 * ns, 0.03);
                self.gain = 0.86;
            }
            Cowbell707 => {
                self.metal(
                    &[560.0, 845.0],
                    r,
                    0.42,
                    260.0,
                    2800.0 * t,
                    0.9,
                    8.0,
                    6000.0 * t,
                    0.0,
                    0.28 * d,
                    0.0,
                    0.0,
                );
                self.gain = 0.69;
            }
            Clap707 => {
                self.clap(1500.0 * t, 0.7, 800.0 * t, 1.5, 9.0, 0.007, 0.13 * d);
                self.gain = 0.72;
            }

            // ---------------- TR-606 ----------------
            // Short, clicky, almost no sustain — the anti-808 kick.
            Kick606 => {
                self.tone(58.0 * r, 1.0, 0.95, 0.19 * d);
                self.pitch_drop(0.012);
                self.click(0.45 * atk, 0.003, 2200.0 * t);
                self.gain = 1.01;
            }
            Snare606 => {
                self.tone(190.0 * r, 0.32 * ts, 0.18, 0.07 * d);
                self.tone(380.0 * r, 0.22 * ts, 0.18, 0.05 * d);
                self.pitch_drop(0.008);
                self.noise(3000.0 * t, 0.45, 1500.0 * t, 1.25 * ns, 0.14 * d);
                self.gain = 0.60;
            }
            ClosedHat606 => {
                self.metal(
                    &METAL_808,
                    1.15 * r,
                    2.6,
                    7800.0 * t,
                    12000.0 * t,
                    1.2,
                    7.0,
                    19000.0,
                    0.0,
                    0.21 * d,
                    0.0,
                    0.0,
                );
                self.gain = 0.36;
            }
            OpenHat606 => {
                self.metal(
                    &METAL_808,
                    1.15 * r,
                    2.15,
                    7400.0 * t,
                    12000.0 * t,
                    1.2,
                    7.0,
                    19000.0,
                    0.0,
                    0.09,
                    1.60 * d,
                    0.7,
                );
                self.gain = 0.44;
            }
            Tom606 => {
                self.tone(f0, 1.0, 0.40, 0.28 * d);
                self.pitch_drop(0.045);
                self.noise(2800.0 * t, 0.6, 1200.0, 0.08 * ns, 0.02);
                self.gain = 0.87;
            }
            Cymbal606 => {
                self.metal(
                    &METAL_808,
                    1.35 * r,
                    1.25,
                    4200.0 * t,
                    9500.0 * t,
                    0.6,
                    7.0,
                    19000.0,
                    0.0,
                    0.30,
                    1.1 * d,
                    0.8,
                );
                self.gain = 0.41;
            }
        }
    }

    // -- audio -------------------------------------------------------------

    /// One mono sample. Allocation-free, branch-light, always finite.
    pub fn render(&mut self, p: &DrumMachineParams) -> f32 {
        if !self.active {
            return 0.0;
        }
        let sr = self.sr;
        let mut out = 0.0f32;
        let mut env_peak = 0.0f32;

        // Shared pitch envelope: the bridged-T's initial swoop.
        let pe = self.pitch_env.process();

        for i in 0..self.n_tone {
            let e = self.tone_env[i].process();
            env_peak = env_peak.max(e * self.tone_amp[i]);
            let f = (self.tone_f[i] * (1.0 + self.tone_bend[i] * pe) * self.wheel_bend)
                .clamp(2.0, sr * 0.48);
            let ph = self.tone_ph[i] + f / sr;
            self.tone_ph[i] = if ph >= 1.0 { ph - 1.0 } else { ph };
            out += (self.tone_ph[i] * TAU).sin() * self.tone_amp[i] * e;
        }

        if self.noise_amp > 0.0 {
            // Clap retrigger: three bursts ~10 ms apart, then the tail.
            if self.clap_left > 0 && self.sample >= self.clap_next {
                self.clap_left -= 1;
                self.noise_env
                    .trigger(if self.clap_left == 0 { 1.0 } else { 0.8 });
                if self.clap_left == 0 {
                    self.tail_env.trigger(1.0);
                } else {
                    self.clap_next = self.sample + self.clap_step;
                }
            }
            let e = self.noise_env.process() + self.tail_env.process() * self.tail_amp;
            env_peak = env_peak.max(e * self.noise_amp);
            let n = self.rng.bipolar();
            let f = self.noise_hp.process(self.noise_bp.process(n));
            out += f * self.noise_amp * e;
        }

        if self.n_metal > 0 {
            let mut m = 0.0f32;
            for i in 0..self.n_metal {
                let dt = self.metal_dt[i];
                let ph = self.metal_ph[i] + dt;
                self.metal_ph[i] = if ph >= 1.0 { ph - 1.0 } else { ph };
                m += square(self.metal_ph[i], dt);
            }
            m *= self.metal_norm;
            if self.metal_noise > 0.0 {
                m = m * (1.0 - self.metal_noise) + self.rng.bipolar() * self.metal_noise;
            }
            m = self.metal_hp.process(m);
            m = self.metal_hp2.process(m);
            m = self.metal_peak.process(m);
            m = self.metal_lp.process(m);
            let e = self.metal_env.process() + self.metal_env2.process() * self.metal_env2_amt;
            env_peak = env_peak.max(e * self.metal_amp * 0.35);
            out += m * self.metal_amp * e;
        }

        if self.click_amp > 0.0 {
            let e = self.click_env.process();
            let c = self.click_hp.process(self.rng.bipolar());
            out += c * self.click_amp * e;
        }

        // `level` is read per sample so a moving fader tracks a long sub note;
        // everything else is latched at note_on, as the hardware latches its
        // trigger circuit. It is smoothed over ~5 ms because it multiplies the
        // whole voice and a host delivers it in block-sized steps.
        let level_target = if p.level.is_finite() {
            p.level.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.level_z += (level_target - self.level_z) * self.level_coef;
        if self.level_z < 1.0e-9 {
            self.level_z = 0.0; // a fader held at zero must not leave a denormal
        }
        let mut y = out * self.gain * self.level_z;
        if self.drive_g > 1.001 {
            y = (y * self.drive_g).tanh() * self.drive_comp;
        }
        // DC first, then the converter. The offsets worth removing come from
        // the pitch envelope and the drive stage, both upstream of here, and
        // running the blocker *after* the sample-and-hold instead would
        // differentiate its staircase: a one-pole DC blocker has an impulse
        // response summing to ~2, so every held step arrived amplified and the
        // crushed Kinds peaked ~30% above the uncrushed ones built from the
        // same bank. A converter is the last thing in the chain on the
        // hardware too.
        y = self.dc.process(y);
        y = self.crush.process(y);

        if self.released {
            self.rel *= self.rel_coef;
            y *= self.rel;
            if self.rel < 1.0e-4 {
                self.active = false;
            }
        }

        self.sample += 1;
        // Free the voice once every generator has decayed away.
        if env_peak < 3.0e-5 {
            self.silent_for += 1;
            if self.silent_for > 512 {
                self.active = false;
            }
        } else {
            self.silent_for = 0;
        }
        if self.sample > self.max_samples {
            self.active = false;
        }

        if !y.is_finite() {
            // Cannot happen with clamped coefficients, but a stuck NaN would
            // poison the whole mix, so bail out rather than hope.
            self.active = false;
            self.reset();
            return 0.0;
        }
        // Output amp. `soft_clip` is transparent for everything the calibrated
        // gains produce at sane settings and rounds off the transients that a
        // six-oscillator bank throws at extreme TUNE/TONE; the clamp behind it
        // is a guard rail that never fires on real signal.
        soft_clip(y).clamp(-OUT_CEIL_HARD, OUT_CEIL_HARD)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::dominant_bin;
    use crate::note::note_to_hz;

    fn render_kind(kind: DrumMachineKind, sr: f32, secs: f32) -> Vec<f32> {
        let p = DrumMachineParams {
            kind,
            ..Default::default()
        };
        render_with(&p, sr, secs, note_to_hz(60.0))
    }

    fn render_with(p: &DrumMachineParams, sr: f32, secs: f32, freq: f32) -> Vec<f32> {
        let mut v = DrumMachineVoice::new(sr);
        let mut rng = Rng::new(0xDEAD_BEEF);
        v.note_on(freq, 1.0, p, &mut rng);
        let n = (sr * secs) as usize;
        (0..n).map(|_| v.render(p)).collect()
    }

    fn peak(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0f32, |m, &x| m.max(x.abs()))
    }

    /// Asserting `<= OUT_CEIL_HARD` would be vacuous: `render` clamps there, so
    /// the assertion holds even when the voice is hard-clipping every
    /// transient. Every level assertion below is against a threshold strictly
    /// inside the clamp, and `no_kind_reaches_the_guard_rail` checks the clamp
    /// is never reached at all.
    const HEADROOM: f32 = 1.30;

    /// Loudest 10 ms RMS window — the level you actually hear, as opposed to
    /// the single highest sample. A six-square bank has a crest factor around
    /// 9, so peak alone says almost nothing about how loud a hat is.
    fn body_level(buf: &[f32], sr: f32) -> f32 {
        let w = ((sr * 0.010) as usize).max(1);
        buf.chunks(w)
            .map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt())
            .fold(0.0f32, f32::max)
    }

    /// Gains are calibrated against each Kind's *body*, not its peak. Chasing
    /// peaks would mean pulling the 909 open hat down 5 dB to accommodate the
    /// two samples per hit where all six oscillators of the bank happen to line
    /// up — which is what the output saturator is for. What must hold is that
    /// the kit is balanced, that nothing approaches the guard rail, and that
    /// the saturator stays an occasional transient rounder rather than becoming
    /// a permanently-engaged limiter.
    #[test]
    fn every_kind_is_audible_and_bounded() {
        for &sr in &[44100.0f32, 96000.0] {
            for &kind in DrumMachineKind::ALL {
                let buf = render_kind(kind, sr, 3.0);
                assert!(
                    buf.iter().all(|x| x.is_finite()),
                    "{} at {} Hz produced a non-finite sample",
                    kind.name(),
                    sr
                );
                let pk = peak(&buf);
                assert!(
                    pk > 0.02,
                    "{} at {} Hz is inaudible: {}",
                    kind.name(),
                    sr,
                    pk
                );
                assert!(
                    pk < HEADROOM,
                    "{} at {} Hz peaks at {} — too close to the guard rail",
                    kind.name(),
                    sr,
                    pk
                );

                let body = body_level(&buf, sr);
                assert!(
                    (0.05..=0.70).contains(&body),
                    "{} at {} Hz sits at {:.4} RMS — it is out of balance with the \
                     rest of the kit (or its gain was calibrated against a spike)",
                    kind.name(),
                    sr,
                    body
                );

                let saturated = buf.iter().filter(|x| x.abs() > OUT_KNEE).count();
                assert!(
                    saturated * 2000 < buf.len(),
                    "{} at {} Hz spends {} of {} samples in the saturator — that is a \
                     limiter, not a transient rounder",
                    kind.name(),
                    sr,
                    saturated,
                    buf.len()
                );
            }
        }
    }

    #[test]
    fn extreme_params_stay_bounded() {
        for &sr in &[44100.0f32, 48000.0, 96000.0, 192000.0] {
            for &kind in DrumMachineKind::ALL {
                for &(tune, decay, tone, snappy, drive, crush) in &[
                    (24.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32),
                    (24.0, 0.0, 0.0, 1.0, 1.0, -1.0),
                    // TONE at minimum pulls every filter corner down an octave,
                    // which is what lets the metal bank's fundamentals through.
                    (36.0, 1.0, 0.0, 1.0, 0.0, 0.0),
                    (-36.0, 1.0, 0.0, 0.0, 0.0, 0.0),
                    (0.0, 1.0, 0.0, 1.0, 0.0, 0.0),
                ] {
                    let p = DrumMachineParams {
                        kind,
                        tune,
                        decay,
                        tone,
                        snappy,
                        attack: 1.0,
                        drive,
                        bitcrush: crush,
                        glide: 1.0,
                        level: 1.0,
                    };
                    // Also hammer the top of the keyboard, where naive
                    // coefficients would go past Nyquist.
                    for &midi in &[24.0f32, 60.0, 96.0, 108.0] {
                        let buf = render_with(&p, sr, 1.5, note_to_hz(midi));
                        let pk = peak(&buf);
                        assert!(
                            buf.iter().all(|x| x.is_finite()),
                            "{} produced a non-finite sample at {} Hz, tune {}",
                            kind.name(),
                            sr,
                            tune
                        );
                        assert!(
                            pk < HEADROOM,
                            "{} reached {} at sr {} / tune {} / tone {} / midi {} — \
                             the output stage is being driven into the guard rail",
                            kind.name(),
                            pk,
                            sr,
                            tune,
                            tone,
                            midi
                        );
                    }
                }
            }
        }
    }

    /// The hard clamp in `render` exists to make a NaN or a coefficient blow-up
    /// survivable. If real signal ever touches it, the clamp has silently
    /// become a distortion unit and every "bounded" assertion above stops
    /// meaning anything.
    #[test]
    fn no_kind_reaches_the_guard_rail() {
        for &kind in DrumMachineKind::ALL {
            for &(tune, tone, drive) in &[
                (0.0f32, 0.5f32, 0.0f32),
                (24.0, 0.0, 0.0),
                (36.0, 0.0, 1.0),
                (-36.0, 1.0, 0.0),
            ] {
                let p = DrumMachineParams {
                    kind,
                    tune,
                    decay: 1.0,
                    tone,
                    snappy: 1.0,
                    attack: 1.0,
                    drive,
                    bitcrush: 0.0,
                    glide: 1.0,
                    level: 1.0,
                };
                let buf = render_with(&p, 44100.0, 1.5, note_to_hz(84.0));
                let stuck = buf.iter().filter(|x| x.abs() >= OUT_CEIL_HARD).count();
                assert_eq!(
                    stuck,
                    0,
                    "{} hit the guard rail on {} samples (tune {}, tone {})",
                    kind.name(),
                    stuck,
                    tune,
                    tone
                );
            }
        }
    }

    #[test]
    fn soft_clip_is_transparent_then_bounded() {
        assert_eq!(soft_clip(0.0), 0.0);
        for &x in &[0.1f32, -0.4, 0.7, OUT_KNEE, -OUT_KNEE] {
            assert_eq!(soft_clip(x), x, "saturator coloured {} below the knee", x);
        }
        // Monotonic, odd, and asymptotic to OUT_CEIL from below.
        let mut prev = soft_clip(OUT_KNEE);
        for i in 1..2000 {
            let x = OUT_KNEE + i as f32 * 0.05;
            let y = soft_clip(x);
            assert!(y > prev, "saturator is not monotonic at {}", x);
            assert!(y < OUT_CEIL, "saturator passed its asymptote at {}", x);
            assert_eq!(soft_clip(-x), -y, "saturator is not odd at {}", x);
            prev = y;
        }
    }

    #[test]
    fn every_kind_frees_its_voice() {
        let sr = 44100.0f32;
        for &kind in DrumMachineKind::ALL {
            let p = DrumMachineParams {
                kind,
                ..Default::default()
            };
            let mut v = DrumMachineVoice::new(sr);
            let mut rng = Rng::new(1);
            v.note_on(note_to_hz(60.0), 1.0, &p, &mut rng);
            for _ in 0..(sr * 12.0) as usize {
                v.render(&p);
            }
            assert!(!v.is_active(), "{} never went inactive", kind.name());
        }
    }

    /// The DECAY knob multiplies every envelope by up to 4x, and the slow half
    /// of the two-stage metal envelope is the longest thing in the module. A
    /// voice that outlives the pool at the top of its own knob range is a
    /// polyphony leak that only shows up on the settings people actually use
    /// for crashes and 808 tails.
    #[test]
    fn every_kind_frees_its_voice_at_maximum_decay() {
        for &sr in &[44100.0f32, 192000.0] {
            for &kind in DrumMachineKind::ALL {
                let p = DrumMachineParams {
                    kind,
                    decay: 1.0,
                    tone: 0.0,
                    glide: 1.0,
                    ..Default::default()
                };
                let mut v = DrumMachineVoice::new(sr);
                let mut rng = Rng::new(11);
                v.note_on(note_to_hz(36.0), 1.0, &p, &mut rng);
                let mut n = 0usize;
                let cap = (sr * 26.0) as usize;
                while v.is_active() && n < cap {
                    v.render(&p);
                    n += 1;
                }
                assert!(
                    !v.is_active(),
                    "{} at {} Hz still active after {:.1}s at maximum decay",
                    kind.name(),
                    sr,
                    n as f32 / sr
                );
            }
        }
    }

    #[test]
    fn note_off_does_not_truncate_one_shots() {
        let sr = 44100.0f32;
        let p = DrumMachineParams {
            kind: DrumMachineKind::Kick808,
            ..Default::default()
        };
        let mut v = DrumMachineVoice::new(sr);
        let mut rng = Rng::new(2);
        v.note_on(note_to_hz(60.0), 1.0, &p, &mut rng);
        for _ in 0..100 {
            v.render(&p);
        }
        v.note_off();
        let tail: Vec<f32> = (0..8192).map(|_| v.render(&p)).collect();
        assert!(peak(&tail) > 0.05, "note_off cut the 808 kick short");
    }

    #[test]
    fn sub808_responds_to_note_off_and_choke_works() {
        let sr = 44100.0f32;
        let p = DrumMachineParams {
            kind: DrumMachineKind::Sub808,
            decay: 1.0,
            ..Default::default()
        };
        let mut v = DrumMachineVoice::new(sr);
        let mut rng = Rng::new(3);
        v.note_on(55.0, 1.0, &p, &mut rng);
        for _ in 0..1000 {
            v.render(&p);
        }
        v.note_off();
        for _ in 0..(sr * 0.6) as usize {
            v.render(&p);
        }
        let after: Vec<f32> = (0..2048).map(|_| v.render(&p)).collect();
        assert!(
            peak(&after) < 0.01,
            "Sub808 ignored note_off: {}",
            peak(&after)
        );

        // The choke path used for closed-hat-cuts-open-hat.
        let p2 = DrumMachineParams {
            kind: DrumMachineKind::OpenHat808,
            ..Default::default()
        };
        let mut h = DrumMachineVoice::new(sr);
        h.note_on(note_to_hz(60.0), 1.0, &p2, &mut rng);
        for _ in 0..500 {
            h.render(&p2);
        }
        h.choke();
        for _ in 0..(sr * 0.05) as usize {
            h.render(&p2);
        }
        assert!(!h.is_active(), "choke failed to free the open hat");
    }

    /// Comparing against a Kind that never touches the RNG (a clave is one sine
    /// and nothing else) would pass no matter what leaked, so the targets here
    /// all pull noise, filters and the clap scheduler. Both voices are
    /// triggered from identically-seeded callers so the comparison is exact.
    #[test]
    fn note_on_reinitialises_a_stolen_voice() {
        let sr = 44100.0f32;
        for &kind in &[
            DrumMachineKind::OpenHat808,
            DrumMachineKind::Snare909,
            DrumMachineKind::Clap808,
            DrumMachineKind::Sub808,
            DrumMachineKind::ClosedHat707,
        ] {
            let p = DrumMachineParams {
                kind,
                ..Default::default()
            };
            // Run a long, loud, completely different circuit into the voice
            // first, and steal it mid-tail.
            let prev = DrumMachineParams {
                kind: DrumMachineKind::Cymbal808,
                decay: 1.0,
                tone: 0.0,
                bitcrush: 1.0,
                drive: 1.0,
                ..Default::default()
            };
            let mut stolen = DrumMachineVoice::new(sr);
            let mut r0 = Rng::new(7);
            stolen.note_on(note_to_hz(48.0), 0.6, &prev, &mut r0);
            for _ in 0..3000 {
                stolen.render(&prev);
            }
            stolen.note_off();
            stolen.choke();
            for _ in 0..64 {
                stolen.render(&prev);
            }

            let mut ra = Rng::new(99);
            let mut rb = Rng::new(99);
            stolen.note_on(note_to_hz(60.0), 1.0, &p, &mut ra);
            let mut fresh = DrumMachineVoice::new(sr);
            fresh.note_on(note_to_hz(60.0), 1.0, &p, &mut rb);

            let diff = (0..16384).fold(0.0f32, |m, _| {
                m.max((stolen.render(&p) - fresh.render(&p)).abs())
            });
            assert_eq!(
                diff,
                0.0,
                "{}: a stolen voice is not bit-identical to a fresh one ({})",
                kind.name(),
                diff
            );
        }
    }

    /// Time in seconds until the signal falls to 1% of its peak and stays there.
    fn ring_time(buf: &[f32], sr: f32) -> f32 {
        let thresh = peak(buf) * 0.01;
        let mut last = 0usize;
        for (i, &x) in buf.iter().enumerate() {
            if x.abs() > thresh {
                last = i;
            }
        }
        last as f32 / sr
    }

    #[test]
    fn kick808_rings_far_longer_than_kick606() {
        let sr = 44100.0f32;
        let a = ring_time(&render_kind(DrumMachineKind::Kick808, sr, 4.0), sr);
        let b = ring_time(&render_kind(DrumMachineKind::Kick606, sr, 4.0), sr);
        assert!(
            a > b * 3.0,
            "808 kick tail {}s should dwarf the 606's {}s",
            a,
            b
        );
    }

    #[test]
    fn sub808_tracks_pitch_across_the_keyboard() {
        let sr = 44100.0f32;
        const N: usize = 16384;
        for &midi in &[24.0f32, 31.0, 36.0, 43.0, 48.0] {
            let f = note_to_hz(midi);
            let p = DrumMachineParams {
                kind: DrumMachineKind::Sub808,
                decay: 1.0,
                glide: 0.0,
                drive: 0.0,
                ..Default::default()
            };
            let buf = render_with(&p, sr, N as f32 / sr, f);
            let est = dominant_bin(&buf[..N]) as f32 * sr / N as f32;
            let tol = (f * 0.08).max(4.0);
            assert!(
                (est - f).abs() < tol,
                "Sub808 at {:.1} Hz reported {:.1} Hz",
                f,
                est
            );
        }
    }

    #[test]
    fn cowbell808_partials_are_540_and_800() {
        let sr = 44100.0f32;
        const N: usize = 16384;
        let buf = render_kind(DrumMachineKind::Cowbell808, sr, N as f32 / sr);
        let mag = crate::fft::magnitude_spectrum(&buf[..N]);
        let bin_hz = sr / N as f32;
        // Strongest bin within +/-30 Hz of each nominal oscillator, compared
        // against the average level of the band it sits in.
        let mut peaks = [0.0f32; 2];
        for (k, target) in [540.0f32, 800.0].iter().enumerate() {
            let lo = ((target - 30.0) / bin_hz) as usize;
            let hi = ((target + 30.0) / bin_hz) as usize;
            peaks[k] = mag[lo..=hi].iter().fold(0.0f32, |m, &x| m.max(x));
        }
        // Broadband reference: the mean magnitude from 100 Hz to 4 kHz.
        let lo = (100.0 / bin_hz) as usize;
        let hi = (4000.0 / bin_hz) as usize;
        let mean: f32 = mag[lo..=hi].iter().sum::<f32>() / (hi - lo + 1) as f32;
        assert!(
            peaks[0] > mean * 6.0,
            "no 540 Hz cowbell partial: {} vs mean {}",
            peaks[0],
            mean
        );
        assert!(
            peaks[1] > mean * 6.0,
            "no 800 Hz cowbell partial: {} vs mean {}",
            peaks[1],
            mean
        );
    }

    #[test]
    fn clap_actually_retriggers() {
        let sr = 44100.0f32;
        let buf = render_kind(DrumMachineKind::Clap808, sr, 0.5);
        // Envelope followed at ~1 ms resolution: the three taps must show up as
        // separate humps inside the first 30 ms.
        let win = (sr * 0.001) as usize;
        let env: Vec<f32> = buf[..(sr * 0.035) as usize].chunks(win).map(peak).collect();
        let humps = env
            .windows(3)
            .filter(|w| w[1] > w[0] * 1.4 && w[1] >= w[2])
            .count();
        assert!(humps >= 2, "clap did not retrigger: {} humps", humps);
    }

    // -- circuit accuracy --------------------------------------------------

    /// Energy in `lo..hi` Hz.
    fn band_energy(buf: &[f32], sr: f32, lo: f32, hi: f32) -> f32 {
        let n = buf.len();
        let mag = crate::fft::magnitude_spectrum(buf);
        let bin = sr / n as f32;
        let a = ((lo / bin) as usize).max(1);
        let b = ((hi / bin) as usize).min(mag.len() - 1);
        mag[a..=b].iter().map(|m| m * m).sum()
    }

    /// Geometric mean over arithmetic mean. ~1 for white noise, near 0 for a
    /// signal made of discrete partials.
    fn flatness(buf: &[f32], sr: f32, lo: f32, hi: f32) -> f32 {
        let n = buf.len();
        let mag = crate::fft::magnitude_spectrum(buf);
        let bin = sr / n as f32;
        let a = ((lo / bin) as usize).max(1);
        let b = ((hi / bin) as usize).min(mag.len() - 1);
        let slice = &mag[a..=b];
        let count = slice.len() as f32;
        let log_sum: f32 = slice.iter().map(|m| (m.max(1.0e-12)).ln()).sum();
        let arith: f32 = slice.iter().sum::<f32>() / count;
        (log_sum / count).exp() / arith.max(1.0e-12)
    }

    /// The 808 has no noise generator in its metal section at all — the hats
    /// and cymbal are six square oscillators and a filter. The 909's are a
    /// stand-in for 6-bit PCM and deliberately mix noise in. If the 808 path
    /// ever grows a noise source it stops being an 808, and this is the
    /// measurement that says so: discrete partials keep spectral flatness low,
    /// noise pushes it toward 1.
    #[test]
    fn metals_808_are_oscillators_and_909_are_noisier() {
        let sr = 44100.0f32;
        const N: usize = 16384;
        let hat808 = render_kind(DrumMachineKind::OpenHat808, sr, N as f32 / sr);
        let hat909 = render_kind(DrumMachineKind::OpenHat909, sr, N as f32 / sr);
        let f808 = flatness(&hat808[..N], sr, 6000.0, 16000.0);
        let f909 = flatness(&hat909[..N], sr, 6000.0, 16000.0);
        assert!(
            f808 < f909 * 0.88,
            "the 808 open hat is not measurably more tonal than the 909's \
             (flatness {:.4} vs {:.4}) — has a noise source crept into the 808 bank?",
            f808,
            f909
        );
        // And the 606 shares the 808's noiseless topology.
        let hat606 = render_kind(DrumMachineKind::OpenHat606, sr, N as f32 / sr);
        let f606 = flatness(&hat606[..N], sr, 6000.0, 16000.0);
        assert!(
            f606 < f909,
            "the 606 open hat should be as oscillator-driven as the 808's: {:.4} vs {:.4}",
            f606,
            f909
        );
    }

    /// The 808 closed hat is the same 800 Hz oscillator the cowbell uses, run
    /// through a much higher band-pass — so its odd harmonics have to be
    /// sitting in the hat's passband. A noise-based hat has no such comb.
    #[test]
    fn closed_hat_808_carries_odd_harmonics_of_the_metal_bank() {
        let sr = 44100.0f32;
        const N: usize = 32768;
        let p = DrumMachineParams {
            kind: DrumMachineKind::ClosedHat808,
            decay: 1.0,
            ..Default::default()
        };
        let buf = render_with(&p, sr, N as f32 / sr, note_to_hz(60.0));
        let mag = crate::fft::magnitude_spectrum(&buf[..N]);
        let bin = sr / N as f32;
        let mean_at = |f: f32, half: f32| -> f32 {
            let lo = (((f - half) / bin) as usize).max(1);
            let hi = ((f + half) / bin) as usize;
            mag[lo..=hi].iter().sum::<f32>() / (hi - lo + 1) as f32
        };
        let peak_at = |f: f32, half: f32| -> f32 {
            let lo = (((f - half) / bin) as usize).max(1);
            let hi = ((f + half) / bin) as usize;
            mag[lo..=hi].iter().fold(0.0f32, |m, &x| m.max(x))
        };
        // 9th and 11th harmonics of the 800 Hz oscillator, both above the
        // 6.8 kHz high-pass.
        for &h in &[7200.0f32, 8800.0] {
            let local = mean_at(h, 400.0);
            let partial = peak_at(h, 40.0);
            assert!(
                partial > local * 3.0,
                "no square-wave partial at {} Hz in the 808 closed hat ({:.5} vs local mean {:.5})",
                h,
                partial,
                local
            );
        }
    }

    /// The band-limiting has to actually be doing something: a square wave has no
    /// harmonics *below* its fundamental, so anything down there is foldover.
    #[test]
    fn the_band_limited_square_suppresses_foldover() {
        let sr = 44100.0f32;
        const N: usize = 8192;
        let f = 2371.0f32;
        let dt = f / sr;
        let mut ph = 0.0f32;
        let mut smooth = vec![0.0f32; N];
        let mut naive = vec![0.0f32; N];
        for i in 0..N {
            ph += dt;
            if ph >= 1.0 {
                ph -= 1.0;
            }
            smooth[i] = square(ph, dt);
            naive[i] = if ph < 0.5 { 1.0 } else { -1.0 };
        }
        let a = band_energy(&smooth, sr, 40.0, f * 0.9);
        let n = band_energy(&naive, sr, 40.0, f * 0.9);
        assert!(
            a < n * 0.5,
            "the square is not reducing foldover: {:.6} vs naive {:.6}",
            a,
            n
        );
    }

    /// `base_crush` has to be wired to the right Kinds: pulling the offset to
    /// -1 cancels the machine-authentic amount, so the PCM machines must change
    /// audibly and the analog ones must not change at all.
    #[test]
    fn only_the_pcm_machines_are_crushed() {
        let sr = 44100.0f32;
        for &kind in DrumMachineKind::ALL {
            let stock = render_kind(kind, sr, 0.5);
            let clean = render_with(
                &DrumMachineParams {
                    kind,
                    bitcrush: -1.0,
                    ..Default::default()
                },
                sr,
                0.5,
                note_to_hz(60.0),
            );
            let diff = stock
                .iter()
                .zip(clean.iter())
                .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
            if kind.base_crush() > 0.0 {
                assert!(
                    diff > 0.005,
                    "{} is documented as crushed but removing the crush changed nothing ({})",
                    kind.name(),
                    diff
                );
            } else {
                assert_eq!(
                    diff,
                    0.0,
                    "{} is an analog circuit but something crushed it ({})",
                    kind.name(),
                    diff
                );
            }
        }
    }

    /// The 808 kick is a bridged-T ringing as a near-pure sine with a long tail
    /// and a *separate* short click, not a generic filtered-noise thump.
    #[test]
    fn kick808_is_a_ringing_sine_plus_a_separate_click() {
        let sr = 44100.0f32;
        const N: usize = 16384;
        let buf = render_kind(DrumMachineKind::Kick808, sr, 1.0);

        // Well after the pitch envelope and the click have gone, the tail must
        // be a single low partial at the 52 Hz factory tuning.
        let start = (sr * 0.15) as usize;
        let tail = &buf[start..start + N];
        let est = dominant_bin(tail) as f32 * sr / N as f32;
        assert!(
            (est - 52.0).abs() < 8.0,
            "808 kick tail is not the 52 Hz bridged-T sine: {:.1} Hz",
            est
        );
        // Near-pure: everything above the third harmonic is tiny.
        let fund = band_energy(tail, sr, 30.0, 80.0);
        let upper = band_energy(tail, sr, 200.0, 8000.0);
        assert!(
            upper < fund * 0.02,
            "808 kick tail is not a near-pure sine (upper {:.6} vs fundamental {:.6})",
            upper,
            fund
        );

        // The click is a *separate* generator, not brightness baked into the
        // body. Turning ATTACK off must change the attack and nothing else:
        // spectral band tests can't show this, because a 52 Hz sine measured
        // in a short window leaks across the whole spectrum and swamps it.
        let click = attack_difference(DrumMachineKind::Kick808, sr);
        assert!(
            click.amplitude > 0.05,
            "the 808 kick has no audible click: {:.4}",
            click.amplitude
        );
        // Only the DC blocker's 45 ms memory should still know the click
        // happened; the generator itself is long gone.
        assert!(
            click.residual_after_50ms < click.amplitude * 0.01,
            "the 808 kick's click is not a separate generator — ATTACK is still \
             changing the sound 50 ms in ({} vs a click of {})",
            click.residual_after_50ms,
            click.amplitude
        );
    }

    struct AttackProbe {
        /// Peak of (ATTACK max - ATTACK off) over the first 20 ms.
        amplitude: f32,
        /// Any difference at all after the click envelope has run out.
        residual_after_50ms: f32,
        /// Click amplitude relative to the drum's own peak.
        relative: f32,
    }

    /// Isolate the click generator by differencing the two extremes of ATTACK.
    /// Nothing else in these Kinds reads ATTACK, so the difference *is* the
    /// click.
    fn attack_difference(kind: DrumMachineKind, sr: f32) -> AttackProbe {
        let mk = |a: f32| DrumMachineParams {
            kind,
            attack: a,
            ..Default::default()
        };
        let loud = render_with(&mk(1.0), sr, 0.5, note_to_hz(60.0));
        let off = render_with(&mk(0.0), sr, 0.5, note_to_hz(60.0));
        let win = (sr * 0.02) as usize;
        let late = (sr * 0.05) as usize;
        let amplitude = loud[..win]
            .iter()
            .zip(off[..win].iter())
            .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
        let residual_after_50ms = loud[late..]
            .iter()
            .zip(off[late..].iter())
            .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
        AttackProbe {
            amplitude,
            residual_after_50ms,
            relative: amplitude / peak(&off).max(1.0e-6),
        }
    }

    /// Sample index of the first downward zero crossing. With ATTACK off the
    /// bridged-T Kinds start at phase zero, so this is half the period at the
    /// *top* of the pitch envelope — a direct, leakage-free read of how far and
    /// how fast the pitch swoops.
    fn first_half_cycle(kind: DrumMachineKind, sr: f32) -> f32 {
        let p = DrumMachineParams {
            kind,
            attack: 0.0,
            ..Default::default()
        };
        let buf = render_with(&p, sr, 0.2, note_to_hz(60.0));
        let mut seen_positive = false;
        for (i, &x) in buf.iter().enumerate() {
            if x > 0.01 {
                seen_positive = true;
            } else if seen_positive && x < 0.0 {
                return i as f32 / sr;
            }
        }
        f32::INFINITY
    }

    /// The 909's whole identity versus the 808 is a faster pitch envelope and a
    /// much bigger attack: punch instead of ring.
    #[test]
    fn kick909_is_punchier_and_shorter_than_kick808() {
        let sr = 44100.0f32;
        let k808 = render_kind(DrumMachineKind::Kick808, sr, 3.0);
        let k909 = render_kind(DrumMachineKind::Kick909, sr, 3.0);
        let t808 = ring_time(&k808, sr);
        let t909 = ring_time(&k909, sr);
        assert!(
            t808 > t909 * 2.0,
            "the 808 kick should ring far longer than the 909's: {:.3}s vs {:.3}s",
            t808,
            t909
        );
        // Attack transient, isolated by differencing the ATTACK extremes and
        // scaled by each kick's own body so this is about character, not gain.
        let c808 = attack_difference(DrumMachineKind::Kick808, sr).relative;
        let c909 = attack_difference(DrumMachineKind::Kick909, sr).relative;
        assert!(
            c909 > c808 * 1.8,
            "the 909 kick is not measurably clickier than the 808's: {:.4} vs {:.4}",
            c909,
            c808
        );

        // The pitch envelope: the 909 starts far higher and collapses faster,
        // so its first half-cycle is much shorter.
        let h808 = first_half_cycle(DrumMachineKind::Kick808, sr);
        let h909 = first_half_cycle(DrumMachineKind::Kick909, sr);
        assert!(
            h909 < h808 * 0.87,
            "the 909 pitch envelope is not steeper than the 808's: first half-cycle \
             {:.2} ms vs {:.2} ms",
            h909 * 1000.0,
            h808 * 1000.0
        );
        // And both must actually swoop: a half-cycle at the *resting* pitch
        // would be 1/(2*52) = 9.6 ms for the 808 and 1/(2*55) = 9.1 ms for the
        // 909, so anything near those means the bend is missing.
        assert!(
            h808 < 0.0085 && h909 < 0.0070,
            "a kick is not pitch-bending at all: 808 {:.2} ms, 909 {:.2} ms",
            h808 * 1000.0,
            h909 * 1000.0
        );
    }

    /// The four machines must not be the same circuit under different names.
    #[test]
    fn the_four_machines_are_actually_different() {
        let sr = 44100.0f32;
        let ring = |k| ring_time(&render_kind(k, sr, 4.0), sr);
        let kicks = [
            (DrumMachineKind::Kick808, ring(DrumMachineKind::Kick808)),
            (DrumMachineKind::Kick909, ring(DrumMachineKind::Kick909)),
            (DrumMachineKind::Kick707, ring(DrumMachineKind::Kick707)),
            (DrumMachineKind::Kick606, ring(DrumMachineKind::Kick606)),
        ];
        // 808 longest, 606 shortest, and every pair separated by >15%.
        assert!(
            kicks[0].1 > kicks[1].1 && kicks[1].1 > kicks[2].1 && kicks[2].1 > kicks[3].1,
            "kick tails are not ordered 808 > 909 > 707 > 606: {:?}",
            kicks.map(|(_, t)| t)
        );
        for i in 0..kicks.len() {
            for j in (i + 1)..kicks.len() {
                let (a, b) = (kicks[i].1, kicks[j].1);
                assert!(
                    (a - b).abs() > a.min(b) * 0.15,
                    "{} and {} have effectively the same tail: {:.3}s vs {:.3}s",
                    kicks[i].0.name(),
                    kicks[j].0.name(),
                    a,
                    b
                );
            }
        }
        // No two Kinds may render the same samples.
        let all: Vec<Vec<f32>> = DrumMachineKind::ALL
            .iter()
            .map(|&k| render_kind(k, sr, 0.25))
            .collect();
        for i in 0..all.len() {
            for j in (i + 1)..all.len() {
                let d = all[i]
                    .iter()
                    .zip(all[j].iter())
                    .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
                assert!(
                    d > 1.0e-4,
                    "{} and {} are the same circuit",
                    DrumMachineKind::ALL[i].name(),
                    DrumMachineKind::ALL[j].name()
                );
            }
        }
    }

    /// The Kind the whole engine was asked for. It has to hold pitch across the
    /// bass register *at the settings it ships with* — the earlier version of
    /// this test zeroed GLIDE and DRIVE, which are exactly the two controls
    /// that bend and distort the pitch it is supposed to be tracking.
    #[test]
    fn sub808_is_playable_at_factory_settings() {
        let sr = 44100.0f32;
        const N: usize = 32768;
        for &midi in &[21.0f32, 24.0, 28.0, 31.0, 36.0, 40.0, 43.0, 48.0, 55.0] {
            let f = note_to_hz(midi);
            let p = DrumMachineParams {
                kind: DrumMachineKind::Sub808,
                ..Default::default()
            };
            let buf = render_with(&p, sr, N as f32 / sr, f);
            let est = dominant_bin(&buf[..N]) as f32 * sr / N as f32;
            assert!(
                (est - f).abs() < (f * 0.04).max(3.0),
                "Sub808 at MIDI {} ({:.2} Hz) came out at {:.2} Hz with the factory glide/drive",
                midi,
                f,
                est
            );
        }
    }

    /// A trap 808 is a bass note, not a drum hit: it has to still be there a
    /// bar later, and the DECAY knob has to reach much further than that.
    #[test]
    fn sub808_sustains_like_a_bass_note() {
        let sr = 44100.0f32;
        let stock = render_kind(DrumMachineKind::Sub808, sr, 8.0);
        assert!(
            ring_time(&stock, sr) > 0.8,
            "the factory Sub808 dies in {:.2}s — that is a kick drum, not a bass",
            ring_time(&stock, sr)
        );
        let long = render_with(
            &DrumMachineParams {
                kind: DrumMachineKind::Sub808,
                decay: 1.0,
                ..Default::default()
            },
            sr,
            10.0,
            55.0,
        );
        assert!(
            ring_time(&long, sr) > 3.5,
            "Sub808 at maximum decay only lasts {:.2}s",
            ring_time(&long, sr)
        );
    }

    /// note_off on the sub has to sound like letting go of a bass note, not
    /// like a gate slamming shut.
    #[test]
    fn sub808_release_is_smooth_not_a_cut() {
        let sr = 44100.0f32;
        let p = DrumMachineParams {
            kind: DrumMachineKind::Sub808,
            decay: 1.0,
            ..Default::default()
        };
        let mut v = DrumMachineVoice::new(sr);
        let mut rng = Rng::new(21);
        v.note_on(55.0, 1.0, &p, &mut rng);
        let mut before = 0.0f32;
        for _ in 0..4000 {
            before = v.render(&p);
        }
        v.note_off();
        let first = v.render(&p);
        // One sample either side of note_off must not be a step: at 55 Hz the
        // waveform itself only moves a little per sample.
        assert!(
            (first - before).abs() < 0.05,
            "note_off put a step of {:.4} into the sub",
            (first - before).abs()
        );
        let held: Vec<f32> = (0..(sr * 0.02) as usize).map(|_| v.render(&p)).collect();
        let gone: Vec<f32> = {
            for _ in 0..(sr * 0.28) as usize {
                v.render(&p);
            }
            (0..2048).map(|_| v.render(&p)).collect()
        };
        assert!(
            peak(&gone) < peak(&held) * 0.05,
            "the sub is still ringing 300 ms after note_off: {:.4} vs {:.4}",
            peak(&gone),
            peak(&held)
        );
    }

    /// `level` multiplies the whole voice and a host delivers it in block-sized
    /// steps, so it has to be smoothed or every automation move is a click.
    #[test]
    fn level_moves_do_not_click() {
        let sr = 44100.0f32;
        let mut p = DrumMachineParams {
            kind: DrumMachineKind::Sub808,
            decay: 1.0,
            drive: 0.0,
            ..Default::default()
        };
        let mut v = DrumMachineVoice::new(sr);
        let mut rng = Rng::new(31);
        v.note_on(55.0, 1.0, &p, &mut rng);
        let mut last = 0.0f32;
        let mut natural_step = 0.0f32;
        for _ in 0..4000 {
            let y = v.render(&p);
            natural_step = natural_step.max((y - last).abs());
            last = y;
        }
        // Host yanks the fader shut between blocks.
        p.level = 0.0;
        let y = v.render(&p);
        assert!(
            (y - last).abs() < natural_step * 2.0 + 1.0e-4,
            "a level step produced a {:.4} discontinuity against a natural {:.4}",
            (y - last).abs(),
            natural_step
        );
    }

    /// `choke` has to win over an already-running release, and must never be
    /// what frees a one-shot early.
    #[test]
    fn choke_overrides_a_slower_release() {
        let sr = 44100.0f32;
        let p = DrumMachineParams {
            kind: DrumMachineKind::Sub808,
            decay: 1.0,
            ..Default::default()
        };
        let mut v = DrumMachineVoice::new(sr);
        let mut rng = Rng::new(41);
        v.note_on(55.0, 1.0, &p, &mut rng);
        for _ in 0..2000 {
            v.render(&p);
        }
        v.note_off(); // 140 ms
        v.choke(); //   5 ms — must take precedence
        for _ in 0..(sr * 0.06) as usize {
            v.render(&p);
        }
        assert!(
            !v.is_active(),
            "choke did not override the slower note_off release"
        );
    }

    /// A non-finite parameter from a misbehaving host must not be able to put a
    /// NaN into the mix bus or wedge the voice.
    #[test]
    fn non_finite_parameters_are_survivable() {
        let sr = 48000.0f32;
        for &kind in DrumMachineKind::ALL {
            for slot in 0..8 {
                let mut p = DrumMachineParams {
                    kind,
                    ..Default::default()
                };
                let nan = f32::NAN;
                match slot {
                    0 => p.tune = nan,
                    1 => p.decay = nan,
                    2 => p.tone = nan,
                    3 => p.snappy = f32::INFINITY,
                    4 => p.attack = nan,
                    5 => p.drive = nan,
                    6 => p.bitcrush = nan,
                    _ => p.glide = f32::NEG_INFINITY,
                }
                let buf = render_with(&p, sr, 0.3, note_to_hz(60.0));
                assert!(
                    buf.iter()
                        .all(|x| x.is_finite() && x.abs() <= OUT_CEIL_HARD),
                    "{} produced a bad sample with a non-finite parameter in slot {}",
                    kind.name(),
                    slot
                );
                assert!(
                    peak(&buf) > 0.01,
                    "{} went silent because of a non-finite parameter in slot {}",
                    kind.name(),
                    slot
                );
            }
        }
    }
}
