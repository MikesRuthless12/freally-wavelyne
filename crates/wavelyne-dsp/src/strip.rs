//! ⛔⛔ **THE CHANNEL STRIP'S OWN EFFECTS** — Freally Flipcopy's knob grid on
//! every mixer strip: **Low, Mid, High, Room, Echo, Heat and Pitch Mod.**
//!
//! ▶ **Owner's decision, 2026-10-06:** *"Add Flipcopy's seven per-strip effects
//! to Wavelyne's mixer engine: 3-band EQ, Room, Echo, Heat and Pitch Mod, each
//! saved, undoable, synced in rooms and automatable."* And the rule that came
//! with it: **no knob may be decorative** — every one of the seven changes the
//! sound, and the tests at the bottom of this file measure each one doing it.
//!
//! ## ⛔ An insert on AUDIO, not a patch parameter
//!
//! In Freally MIDI Master the same seven controls are synth-patch parameters —
//! the EQ is the patch's `fx.eq`, reverb and delay are sends, drive is a
//! waveshaper — because there a part is always one synth voice. ⚠ A strip here
//! carries **any** audio: a recorded vocal, a sampler, a hosted plugin. So the
//! seven are one stereo insert that runs on whatever the strip's own chain put
//! out, between its devices and its fader — where a channel strip's own section
//! sits on a console.
//!
//! ## ⛔ The family's order, and the family's Pitch Mod
//!
//! `SynthEngine::process` runs **Pitch Mod → Echo → Room → Heat → EQ**, with the
//! EQ last *"after the drive, where a channel strip's tone section sits"*. This
//! is that order, so a part moved from MIDI Master into Wavelyne keeps the
//! shape of its sound.
//!
//! - **Pitch Mod** is `synth::pitch_fx::PitchFx` itself — Lift, Grain
//!   and Air — MIDI Master's own, at the shared tag. It already processes a
//!   stereo pair of samples, so it runs on audio as it stands, and its own zero
//!   hands its input back bit for bit.
//! - **Echo** is a tempo-synced ping-pong delay on this crate's own
//!   [`crate::delay::DelayLine`] (fractional, so a tempo change glides rather
//!   than clicks), a dotted eighth long, with a darkened feedback path.
//! - **Room** is this crate's own [`crate::fdn::Fdn`] tank — the kernel every
//!   reverb in Wavelyne is built on — fed through a high-pass, so a bass line
//!   does not turn into fog.
//! - **Heat** is the family's drive curve — `tanh((1 + 9·heat)·x) / (1 + heat)`
//!   — run through this crate's antiderivative anti-aliased
//!   [`crate::shaper::Shaper`] rather than a bare `tanh`.
//! - **Low / Mid / High** are the family's three bands — a 120 Hz low shelf, a
//!   1 kHz bell at Q 0.9 and a 6 kHz high shelf, ±18 dB — on this crate's one
//!   filter core, [`crate::filter::Svf`].
//!
//! ⚠ **Echo and Room are SENDS into their own lines, not wet levels.** Turning
//! either knob down stops feeding it, and what is already ringing rings out —
//! which is what MIDI Master's *"a send, not an insert"* means, kept here.
//!
//! ## ⛔⛔ Every knob at its default is EXACT bypass
//!
//! Not "close" — the same bits. A stage whose knob is at rest (its target zero
//! and its glide arrived at zero) is skipped outright, never run at unity, and a
//! strip whose seven knobs have never left their defaults is not put in the
//! render graph at all (see `wavelyne_audio::mixer`). So every project written
//! before this existed, and every test that renders one, sounds exactly as it
//! did. ⚠ One turned back down stays in a live plan (CRR-1) — it glides and
//! rings out — and once every stage has left the path it hands each block back
//! untouched, the same bits again.
//!
//! ## ⛔ The audio thread
//!
//! Every buffer is sized in [`StockDevice::prepare`]. [`StockDevice::set_param`]
//! is a clamp and a store — the swap moves this device's controls on the audio
//! thread (`wavelyne_audio::rack`), and `tests/audio_thread.rs` holds it to zero
//! allocations. Every knob glides over ~30 ms, so a jump is never a click.
//!
//! ## ⛔⛔ And Handscore's two: Granular and the strip compressor (TASK-423)
//!
//! ▶ **The owner's answer, 2026-11-04 (FR-130):** *"all of them"* — the seven,
//! plus Freally Handscore's **Granular** and its **strip compressor**, in
//! Handscore's order after the tone section: **… → EQ → Granular → the
//! compressor**, then the fader.
//!
//! - **Granular** is [`crate::granular::Granular`] — Handscore's own code, the
//!   core `Wavelyne Granular Wash` runs — on the strip's audio: a grain cloud read from
//!   the strip's own last seconds, feedback echoes, a diffusing wash and width,
//!   raised together by one knob. ⛔ At 0 it is not there (the stage is out of
//!   the path, the same bits) — once its 30 ms glide has landed: it glides in
//!   and out like every knob here, never a click (425.2). ⛔ Out of the path it
//!   still LISTENS (425.2, DR4): its ring is written from the strip's audio,
//!   the block left untouched, so turned up it reads the strip's last seconds
//!   at once, as `Wavelyne Granular Wash` and Handscore's strip do. Seeded from the
//!   project and the strip, so a render repeats exactly; nothing allocated on
//!   the audio thread.
//! - **The compressor** is Handscore's strip compressor, which was a port of
//!   `Wavelyne Compressor`'s own (its PRD FR-104: *"Wavelyne's gain computer,
//!   ported"*) — so it is built here from the same parts, never a second
//!   compressor: [`crate::devices::gain_reduction_db`]'s quadratic knee (6 dB,
//!   Handscore's), one detector linked across the pair, each channel high-passed
//!   at 20 Hz before it is rectified, `Hybrid` sensing (RMS with peak safety),
//!   feed-forward, no look-ahead — no latency, so nothing moves for PDC. A
//!   switch, off by default (off, it is out of the path — once its ~30 ms
//!   crossfade has landed: switched either way while it plays, it fades, never
//!   a click, 425.2), then threshold, ratio, attack, release and makeup; its
//!   gain reduction is read back for the strip's light
//!   ([`StockDevice::reduction_db`]).

use synth::pitch_fx::PitchFx;

use crate::devices::strip_voicing::CompressorVoicing;
use crate::devices::{DryPath, Narrowed};
use crate::envelope::{Detection, Follower};
use crate::granular::{seed_for, Granular};

use crate::delay::DelayLine;
use crate::device::{
    Block, Category, DeviceSpec, Domain, ParamSpec, Status, StockDevice, Taper, Unit,
};
use crate::face::Face;
use crate::fdn::Fdn;
use crate::filter::{flush_denormal, Band, OnePole, Svf};
use crate::shaper::{Curve, Shaper};

/// ⛔ **The strip's id in the render rack.**
///
/// ⚠ **Deliberately NOT in [`crate::registry::ALL`].** The roster is what a
/// producer browses and drops onto a chain; the strip's own section is not a
/// device anybody adds — every strip has one, drawn as its knob grid. Listed
/// there, it would be a card in the browser, a device a project file could name
/// and a second way to own the same seven numbers.
pub const TYPE_ID: &str = "strip";

/// How many controls the strip has: the seven, Granular, the compressor's
/// switch and five settings (TASK-423), Heat's character (TASK-864), and the
/// compressor's source and Tame (TASK-867).
pub const KNOBS: usize = 17;

/// ⛔ **How many of them are effect knobs whose zero is the stage out of the
/// path** — the seven and Granular. The compressor's settings are not: its
/// switch decides.
pub const EFFECT_KNOBS: usize = 8;

/// ⛔ **The EQ's travel either side of flat**, in decibels — Flipcopy's ±18.
pub const EQ_RANGE_DB: f64 = 18.0;

/// The low shelf's knob, by index into [`PARAMS`].
pub const LOW: usize = 0;
/// The mid bell's knob.
pub const MID: usize = 1;
/// The high shelf's knob.
pub const HIGH: usize = 2;
/// The reverb send.
pub const ROOM: usize = 3;
/// The delay send.
pub const ECHO: usize = 4;
/// The drive.
pub const HEAT: usize = 5;
/// The Pitch Mod macro.
pub const PITCH_MOD: usize = 6;
/// Granular — TASK-423.
pub const GRANULAR: usize = 7;
/// The compressor's switch: under a half is off. ⚠ Its glide is the
/// compressor's crossfade in and out of the path (425.2, DR6).
pub const COMPRESSOR_ON: usize = 8;
/// The compressor's threshold, dB.
pub const COMPRESSOR_THRESHOLD: usize = 9;
/// Its ratio.
pub const COMPRESSOR_RATIO: usize = 10;
/// Its attack, ms.
pub const COMPRESSOR_ATTACK: usize = 11;
/// Its release, ms.
pub const COMPRESSOR_RELEASE: usize = 12;
/// Its makeup, dB.
pub const COMPRESSOR_MAKEUP: usize = 13;
/// ⛔ Heat's character (TASK-864): which engine the Heat knob drives. See
/// [`Character`]. ⚠ Appended, so every list of knobs written before it reads
/// the same, and never moved on the audio thread
/// ([`StockDevice::param_is_realtime`]).
pub const HEAT_CHARACTER: usize = 14;
/// ⛔ What the strip compressor is compressing (TASK-867) — see [`Source`]. ⚠
/// Appended, as every control since the first seven has been.
pub const COMPRESSOR_SOURCE: usize = 15;
/// ⛔ Tame (TASK-867): how much of a ringing resonance `Wavelyne Resonance`'s
/// engine takes off, 0 to 1. ⚠ Its first move off zero builds that engine, so
/// the graph makes that one move by building the strip fresh
/// ([`StockDevice::param_is_realtime`]); with the engine here it is a knob like
/// any other.
pub const TAME: usize = 16;

/// ⛔⛔ **WHAT THE STRIP'S HEAT IS MADE OF** — TASK-864, the owner's *"tape,
/// tube, soft, clip for built-in"* (2026-11-14).
///
/// Each character is a device's own engine, never a second: the strip builds
/// that device and its Heat knob drives it.
///
/// - **Heat** is the strip's drive as it always was, and the default, so every
///   project written before the characters sounds the same to the bit.
/// - **Tape** is `Wavelyne Tape`'s machine.
/// - **Tube** is `Wavelyne Tube Saturator`'s stage.
/// - **Soft** is the shared anti-aliased [`Shaper`] on its soft cubic knee,
///   under Heat's own drive law.
/// - **Clip** is `Wavelyne Clipper`'s curve.
///
/// ⚠ **Tape, Tube and Clip are oversampled, as those devices are, so they are
/// late by their oversamplers' latency.** The strip declares it
/// ([`StockDevice::latency_samples`]) and the graph compensates, exactly as for
/// the device on a chain. Heat and Soft answer in the same sample.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Character {
    /// The strip's own drive.
    #[default]
    Heat,
    /// `Wavelyne Tape`'s machine.
    Tape,
    /// `Wavelyne Tube Saturator`'s stage.
    Tube,
    /// The shared shaper's soft cubic knee.
    Soft,
    /// `Wavelyne Clipper`'s curve.
    Clip,
}

impl Character {
    /// Every character, in the control's order.
    pub const ALL: [Self; 5] = [Self::Heat, Self::Tape, Self::Tube, Self::Soft, Self::Clip];

    /// The character a control value names. ⚠ Rounded and held in range, so a
    /// value from a file or a lane can never name one that is not there.
    #[must_use]
    pub fn at(value: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = PARAMS[HEAT_CHARACTER].clamp(value) as usize;
        Self::ALL.get(index).copied().unwrap_or_default()
    }

    /// The control value that names this character.
    #[must_use]
    pub fn value(self) -> f64 {
        f64::from(self as u8)
    }

    /// ⛔ **The device whose engine it runs**, by its id on the roster — `None`
    /// for the two the strip runs inline.
    #[must_use]
    pub const fn device(self) -> Option<&'static str> {
        match self {
            Self::Heat | Self::Soft => None,
            Self::Tape => Some("tape"),
            Self::Tube => Some("tube_saturator"),
            Self::Clip => Some("clipper"),
        }
    }

    /// ⛔ **How Heat drives that device**: the controls it moves, at `heat`
    /// (0 to 1). Written in each device, beside the controls it names
    /// (`crate::devices::strip_voicing`). `None` for the two inline characters.
    #[must_use]
    pub fn voicing(self, heat: f64) -> Option<[(usize, f64); 2]> {
        use crate::devices::strip_voicing;
        match self {
            Self::Heat | Self::Soft => None,
            Self::Tape => Some(strip_voicing::tape(heat)),
            Self::Tube => Some(strip_voicing::tube(heat)),
            Self::Clip => Some(strip_voicing::clip(heat)),
        }
    }

    /// The curve the inline stage runs: Heat's `tanh`, or Soft's cubic.
    const fn curve(self) -> Curve {
        match self {
            Self::Soft => Curve::Cubic,
            _ => Curve::Tanh,
        }
    }
}

/// ⛔⛔ **WHAT THE STRIP COMPRESSOR IS COMPRESSING** — TASK-867, the owner's
/// *"comp has general, vocal, guitar, bass, synthesizer, drums"* (2026-11-14).
///
/// The strip has one compressor, and a source is how it listens and moves:
/// how its level is heard, how its attack and its release follow their knobs,
/// its knee, how much of the ratio knob it applies and where its detector is
/// high-passed. Each is one of `Wavelyne Compressor`'s styles, whose law is
/// where the numbers come from (`crate::devices::strip_voicing::compressor`).
///
/// - **General** is the strip compressor as it always was, and the default,
///   so every project written before the sources sounds the same to the bit.
/// - **Levelling**, **Optical**, **Slow optical**, **Clean** and **Fast** are that
///   device's Gentle, optical, slow optical, Pure and FET styles.
///
/// ⛔⛔ **Named by how it behaves, never by an instrument** (2026-12-05 night, the owner's
/// *"Name by what they do"*): naming an instrument here, which then picks stored settings, is
/// close to Landr's US 9,304,988 B2 claim 3 (information about the audio entered in the
/// interface picks a stored record; `docs/legal/decisions-2026-12-05.md` § 14). They were
/// Vocal, Guitar, Bass, Synth and Drums; a project keeps its choice by its place.
///
/// ⚠ A control like any other: it moves on a running strip. Its detector and
/// its high-pass change at once, behind the follower's own attack and release;
/// its knee, its threshold's offset and its share of the ratio glide, so a
/// source chosen while the compressor is reducing never steps the gain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    /// The strip compressor as it always was.
    #[default]
    General,
    /// Levelled, never grabbed.
    Levelling,
    /// An optical cell's soft hold: the attack's edge kept.
    Optical,
    /// A slow optical cell: the onset through, the body held.
    SlowOptical,
    /// Clean and even: fast changes held tight.
    Clean,
    /// Fast: peaks caught at once and let go fast.
    Fast,
}

impl Source {
    /// Every source, in the control's order.
    pub const ALL: [Self; 6] = [
        Self::General,
        Self::Levelling,
        Self::Optical,
        Self::SlowOptical,
        Self::Clean,
        Self::Fast,
    ];

    /// The source a control value names. ⚠ Rounded and held in range, as
    /// [`Character::at`] is.
    #[must_use]
    pub fn at(value: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = PARAMS[COMPRESSOR_SOURCE].clamp(value) as usize;
        Self::ALL.get(index).copied().unwrap_or_default()
    }

    /// The control value that names this source.
    #[must_use]
    pub fn value(self) -> f64 {
        f64::from(self as u8)
    }

    /// ⛔ **How the compressor listens and moves for it.** General's is the
    /// strip's own constants; the others are written in `Wavelyne Compressor`,
    /// beside the styles they are.
    fn voicing(self) -> CompressorVoicing {
        crate::devices::strip_voicing::compressor(self as usize).unwrap_or(GENERAL)
    }
}

/// ⛔ **General**: the strip compressor's own listening, as it has always been.
const GENERAL: CompressorVoicing = CompressorVoicing {
    detection: Detection::Hybrid,
    attack: 1.0,
    release: 1.0,
    knee_db: COMPRESSOR_KNEE_DB,
    ratio: 1.0,
    sidechain_hz: COMPRESSOR_SIDECHAIN_HZ,
    threshold_offset_db: 0.0,
};

/// Where a source's knee sits in `StripFx::compressor_voice`, its three
/// gliding numbers.
const VOICE_KNEE: usize = 0;
/// Its threshold's offset.
const VOICE_OFFSET: usize = 1;
/// Its share of the ratio.
const VOICE_RATIO: usize = 2;

/// ⛔ **The device Tame runs** (TASK-867), by its id on the roster.
const TAME_DEVICE: &str = "resonance";

/// ⛔ **How much of Tame's travel fades that device in from the dry sound**
/// (TASK-867): its first hundredth, as a character's is ([`ENGINE_FADE_IN`]).
/// At zero the strip passes what came in, to the bit; past the knob's first
/// notch it passes the device alone, to the bit.
const TAME_FADE_IN: f64 = 0.01;

/// ⛔ **How many frames a character's device runs at a time** (TASK-864). ⚠ A
/// device reads its controls once a block, and `Wavelyne Tube Saturator` and
/// `Wavelyne Clipper` do not glide their Drive, so a Heat turned in one block
/// was a step of decibels. Told where Heat's own 30 ms glide stands every 32
/// frames, the largest step is about half a decibel, and the rest are smaller.
const ENGINE_CHUNK: usize = 32;

/// ⛔ **How much of Heat's travel fades a character's device in from the dry
/// sound** (TASK-864): its first hundredth, the knob's first notch. ⚠ Far
/// shorter than the inline stage's tenth, on purpose: Tape's wet side wobbles
/// in time against the dry one, and a blend of the two that lingered would be a
/// flanger. Past the first notch only the device is heard.
const ENGINE_FADE_IN: f64 = 0.01;

/// ⛔ **Soft's ceiling before it is scaled** (TASK-864): the cubic `x − x³/3`
/// tops out at ⅔, so it is run at `drive·x·⅔` and scaled back by 1½. Its slope
/// at zero is then the drive and its ceiling one — Heat's own, so Soft differs
/// from Heat by the shape of its knee and nothing else.
const SOFT_CEILING: f64 = 2.0 / 3.0;

/// ⛔ **The controls, in [`StripKnobs::params`] order.**
///
/// ⚠ Every effect knob's default is zero, and zero is the stage switched out;
/// the compressor is off by default, its settings at Handscore's starting point.
pub const PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "low",
        "Low",
        Unit::Decibels,
        -EQ_RANGE_DB,
        EQ_RANGE_DB,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "mid",
        "Mid",
        Unit::Decibels,
        -EQ_RANGE_DB,
        EQ_RANGE_DB,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "high",
        "High",
        Unit::Decibels,
        -EQ_RANGE_DB,
        EQ_RANGE_DB,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new("room", "Room", Unit::None, 0.0, 1.0, 0.0, Taper::Linear, 2),
    ParamSpec::new("echo", "Echo", Unit::None, 0.0, 1.0, 0.0, Taper::Linear, 2),
    ParamSpec::new("heat", "Heat", Unit::None, 0.0, 1.0, 0.0, Taper::Linear, 2),
    ParamSpec::new(
        "pitchMod",
        "Pitch Mod",
        Unit::None,
        0.0,
        1.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "granular",
        "Granular",
        Unit::None,
        0.0,
        1.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("compressorOn", "Compressor", &["Off", "On"], 0.0),
    ParamSpec::new(
        "compressorThreshold",
        "Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -18.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "compressorRatio",
        "Ratio",
        Unit::Ratio,
        1.0,
        20.0,
        4.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "compressorAttack",
        "Attack",
        Unit::Milliseconds,
        0.05,
        300.0,
        10.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "compressorRelease",
        "Release",
        Unit::Milliseconds,
        5.0,
        3_000.0,
        150.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "compressorMakeup",
        "Makeup",
        Unit::Decibels,
        -12.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⛔ TASK-864, appended. In [`Character::ALL`]'s order.
    ParamSpec::choice(
        "heatCharacter",
        "Character",
        &["Heat", "Tape", "Tube", "Soft", "Clip"],
        0.0,
    ),
    // ⛔ TASK-867, appended. In [`Source::ALL`]'s order.
    ParamSpec::choice(
        "compressorSource",
        "Style",
        &[
            "General",
            "Levelling",
            "Optical",
            "Slow optical",
            "Clean",
            "Fast",
        ],
        0.0,
    ),
    ParamSpec::new("tame", "Tame", Unit::None, 0.0, 1.0, 0.0, Taper::Linear, 2),
];

/// ⛔ **What the rack is told this device is** — see [`TYPE_ID`] for why it is
/// not on the roster.
pub static SPEC: DeviceSpec = DeviceSpec {
    type_id: TYPE_ID,
    name: "Strip Effects",
    what_it_is:
        "the channel strip's own EQ, room, echo, heat, pitch mod, granular, compressor and tame",
    domain: Domain::Audio,
    category: Category::CoreEffect,
    status: Status::Built,
    face: Face::PLAIN,
    params: PARAMS,
    samples: &[],
    audition: None,
};

/// ⛔ **The knob positions, in the units a producer turns.**
///
/// ⚠ `f64`, because that is what a stock device's controls are; the project
/// stores `f32`, like the fader and the pan, and widening is exact.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripKnobs {
    /// The low shelf, −18 to +18 dB.
    pub eq_low_db: f64,
    /// The mid bell, −18 to +18 dB.
    pub eq_mid_db: f64,
    /// The high shelf, −18 to +18 dB.
    pub eq_high_db: f64,
    /// The reverb send, 0 to 1.
    pub room: f64,
    /// The delay send, 0 to 1.
    pub echo: f64,
    /// The drive, 0 to 1.
    pub heat: f64,
    /// The Pitch Mod macro, 0 to 1.
    pub pitch_mod: f64,
    /// Granular, 0 to 1 — TASK-423.
    pub granular: f64,
    /// The compressor's switch, 0 or 1.
    pub compressor_on: f64,
    /// Its threshold, −60 to 0 dB.
    pub compressor_threshold_db: f64,
    /// Its ratio, 1 to 20.
    pub compressor_ratio: f64,
    /// Its attack, 0.05 to 300 ms.
    pub compressor_attack_ms: f64,
    /// Its release, 5 to 3000 ms.
    pub compressor_release_ms: f64,
    /// Its makeup, −12 to +24 dB.
    pub compressor_makeup_db: f64,
    /// ⛔ Heat's character, as [`Character::value`] — TASK-864.
    pub heat_character: f64,
    /// ⛔ The compressor's source, as [`Source::value`] — TASK-867.
    pub compressor_source: f64,
    /// ⛔ Tame, 0 to 1 — TASK-867.
    pub tame: f64,
}

impl Default for StripKnobs {
    /// Every knob at zero and the compressor off, at [`PARAMS`]' defaults.
    fn default() -> Self {
        let mut params = [0.0; KNOBS];
        for (value, spec) in params.iter_mut().zip(PARAMS) {
            *value = spec.default;
        }
        Self::from_params(params)
    }
}

impl StripKnobs {
    /// ⛔ The knobs as a control list, in [`PARAMS`] order.
    #[must_use]
    pub const fn params(&self) -> [f64; KNOBS] {
        [
            self.eq_low_db,
            self.eq_mid_db,
            self.eq_high_db,
            self.room,
            self.echo,
            self.heat,
            self.pitch_mod,
            self.granular,
            self.compressor_on,
            self.compressor_threshold_db,
            self.compressor_ratio,
            self.compressor_attack_ms,
            self.compressor_release_ms,
            self.compressor_makeup_db,
            self.heat_character,
            self.compressor_source,
            self.tame,
        ]
    }

    /// The inverse of [`Self::params`].
    #[must_use]
    pub const fn from_params(params: [f64; KNOBS]) -> Self {
        let [eq_low_db, eq_mid_db, eq_high_db, room, echo, heat, pitch_mod, granular, compressor_on, compressor_threshold_db, compressor_ratio, compressor_attack_ms, compressor_release_ms, compressor_makeup_db, heat_character, compressor_source, tame] =
            params;
        Self {
            eq_low_db,
            eq_mid_db,
            eq_high_db,
            room,
            echo,
            heat,
            pitch_mod,
            granular,
            compressor_on,
            compressor_threshold_db,
            compressor_ratio,
            compressor_attack_ms,
            compressor_release_ms,
            compressor_makeup_db,
            heat_character,
            compressor_source,
            tame,
        }
    }

    /// ⛔⛔ **Is every stage out of the path?** — the question that decides
    /// whether the strip is in the render graph at all, unless the plan before
    /// had it there and it is ringing out (CRR-1, `wavelyne_audio::mixer`):
    /// every effect knob at zero and the compressor off.
    ///
    /// ⚠ **Exact equality, deliberately**, the rule `EqParams::is_flat` states
    /// in the family: a knob nudged to 0.001 is a knob a producer touched, and
    /// it is heard. `-0.0` is zero. ⚠ The compressor's settings do not count
    /// while it is off: they change nothing then (TASK-423). ⚠ Nor does Heat's
    /// character (TASK-864): with Heat at zero it shapes nothing. ⛔ Tame
    /// (TASK-867) counts: off zero, it is in the path.
    #[must_use]
    pub fn is_bypass(&self) -> bool {
        self.params()[..EFFECT_KNOBS]
            .iter()
            .all(|value| *value == 0.0)
            && !compressor_switched_on(self.compressor_on)
            && self.tame == 0.0
    }
}

/// ⛔ **Whether the compressor's switch reads on** — at or over a half, so a
/// lane drawn across it switches it where it crosses the middle.
fn compressor_switched_on(value: f64) -> bool {
    value >= 0.5
}

/// How long every knob takes to arrive, in seconds — the family's 30 ms.
const GLIDE_SECONDS: f64 = 0.03;

/// How long the echo's time takes to follow a tempo change, in seconds.
const ECHO_TIME_GLIDE_SECONDS: f64 = 0.2;

/// ⚠ A glide within this of its target has arrived, so a knob turned to zero
/// reaches exactly zero and its stage can leave the path.
const SNAP: f64 = 1e-6;

/// ⛔ **A tail quieter than this, over a whole block, is over** (−180 dBFS).
///
/// ⚠ Waiting for a decaying tank to reach exact zero would take minutes — the
/// filters flush at 1e-200 — and the step from here to nothing is far below
/// anything a 24-bit file can hold.
const TAIL_FLOOR: f64 = 1e-9;

/// The longest echo, in seconds. ⚠ A dotted eighth at 45 BPM, and the memory
/// the line reserves.
const MAX_ECHO_SECONDS: f64 = 1.0;
/// The shortest, so a silly tempo is a slapback and not a comb filter.
const MIN_ECHO_SECONDS: f64 = 0.06;
/// The echo's feedback with the knob barely open, and how much more at full.
const ECHO_FEEDBACK: (f64, f64) = (0.3, 0.35);
/// How loud the echoes sit against the dry signal.
const ECHO_LEVEL: f64 = 0.7;
/// The feedback path's top and bottom, so repeats darken and never boom.
const ECHO_TONE_HZ: (f64, f64) = (150.0, 4_500.0);

/// The room's decay, in seconds.
const ROOM_DECAY_SECONDS: f64 = 1.8;
/// Where the room's tail darkens.
const ROOM_DAMPING_HZ: f64 = 6_500.0;
/// What is kept out of the room, so a bass line does not become fog.
const ROOM_HIGH_PASS_HZ: f64 = 200.0;
/// How loud the room sits against the dry signal.
const ROOM_LEVEL: f64 = 0.9;

/// ⚠ How much of the heat knob it takes for the drive to be fully in — so the
/// knob's first tenth crossfades in from exact bypass rather than stepping.
const HEAT_FADE_IN: f64 = 0.1;

/// The low shelf's corner — the family's.
const LOW_HZ: f64 = 120.0;
/// The mid bell's centre and width — the family's.
const MID_HZ: f64 = 1_000.0;
/// ⛔ The strip compressor's knee, dB — Handscore's default, fixed (TASK-423:
/// the owner's list is threshold, ratio, attack, release and makeup).
const COMPRESSOR_KNEE_DB: f64 = 6.0;
/// Where the compressor's detector is high-passed, so the lows do not duck
/// everything — Handscore's (and `Wavelyne Compressor`'s lowest) 20 Hz.
const COMPRESSOR_SIDECHAIN_HZ: f64 = 20.0;
/// The mid bell's Q.
const MID_Q: f64 = 0.9;
/// The high shelf's corner — the family's.
const HIGH_HZ: f64 = 6_000.0;
/// How often the EQ's coefficients follow a gliding gain, in samples.
const EQ_RECOMPUTE_EVERY: u32 = 16;

/// ⛔ **One knob, gliding** — target set by [`StockDevice::set_param`], value
/// stepped once per sample.
#[derive(Clone, Copy, Debug, Default)]
struct Glide {
    value: f64,
    target: f64,
}

impl Glide {
    #[inline]
    fn step(&mut self, coefficient: f64) -> f64 {
        let gap = self.target - self.value;
        if gap.abs() < SNAP {
            self.value = self.target;
        } else {
            self.value += gap * coefficient;
        }
        self.value
    }

    /// ⚠ Target zero AND arrived there — the one state a stage may leave in.
    fn at_rest(self) -> bool {
        self.target == 0.0 && self.value == 0.0
    }
}

/// ⛔⛔ **Heat's dry side, made late by as much as its wet side is — without
/// losing any top** (CRR-6). A first-order Thiran all-pass: `lag` samples late
/// at low frequencies, every frequency at its own level.
///
/// ▶ **Why the dry side needs it.** [`Shaper`] is first-order antiderivative
/// anti-aliasing, and in its near-linear region it answers
/// `g·(x[n] + x[n−1])/2`: the signal HALF A SAMPLE LATE. The knob's first
/// tenth blends that with the dry signal, and a blend of two copies half a
/// sample apart is a comb, not a fade — at heat 0.05 it works out about 1.2 dB
/// under the two sides' own levels at 16 kHz, so turning Heat barely up dulled
/// the top.
///
/// ⚠ **The lag follows the blend, from 0 to ½** (see `StripFx::frame`), rather
/// than sitting at ½. A dry side switched to half a sample late the instant
/// Heat left zero would be a jump in time — a click on anything bright — at
/// every engage and every release. ⚠ And an all-pass, not a two-tap average:
/// averaging the dry side too would itself be the treble cut (−6 dB at 16 kHz
/// the moment the knob moved), only sooner.
#[derive(Clone, Copy, Debug, Default)]
struct Lag {
    /// The previous input.
    input: f64,
    /// The previous output.
    output: f64,
}

impl Lag {
    /// ⚠ Where a constant `x` would have left it, so coming into the path is
    /// not a step.
    fn prime(&mut self, x: f64) {
        self.input = x;
        self.output = x;
    }

    /// One sample through, `lag` samples late (`0.0 ..= 0.5` here).
    ///
    /// ⚠ `y[n] = a·(x[n] − y[n−1]) + x[n−1]`, `a = (1 − lag)/(1 + lag)`: at a
    /// lag of zero that is `x[n]` itself, and a constant passes at every lag.
    #[inline]
    fn process(&mut self, x: f64, lag: f64) -> f64 {
        let coefficient = (1.0 - lag) / (1.0 + lag);
        let y = flush_denormal(coefficient.mul_add(x - self.output, self.input));
        self.input = x;
        self.output = y;
        y
    }
}

/// ⛔ A sample a stage may safely hold in its state. A NaN or an infinity that
/// reached a filter or a delay line would stay there for good.
#[inline]
fn sane(sample: f64) -> f64 {
    if sample.is_finite() {
        sample
    } else {
        0.0
    }
}

/// The echo's length, in samples, at `tempo_bpm`: a dotted eighth.
fn echo_samples(tempo_bpm: f64, sample_rate: f64) -> f64 {
    let bpm = if tempo_bpm.is_finite() && tempo_bpm > 0.0 {
        tempo_bpm
    } else {
        120.0
    };
    (0.75 * 60.0 / bpm).clamp(MIN_ECHO_SECONDS, MAX_ECHO_SECONDS) * sample_rate
}

/// The per-sample coefficient of a one-pole that covers 63 % in `seconds`.
fn coefficient(seconds: f64, sample_rate: f64) -> f64 {
    1.0 - crate::filter::time_coefficient(seconds, sample_rate)
}

/// ⛔⛔ **THE STRIP'S SEVEN EFFECTS, AS ONE STEREO INSERT.**
///
/// ⚠ A [`StockDevice`] so the render rack runs it — and, the reason that
/// matters, so the rack CARRIES it across a plan rebuild exactly as it carries
/// a reverb on the chain: a plan is rebuilt on every fader move, and a strip
/// whose room tail reset fifty times a second would be a strip nobody could
/// use. See `wavelyne_audio::rack`.
pub struct StripFx {
    sample_rate: f64,
    /// Per-sample glide coefficient for every knob.
    glide: f64,
    /// Per-sample glide coefficient for the echo's time.
    time_glide: f64,
    knobs: [Glide; KNOBS],

    /// ⛔ The family's Pitch Mod, imported — see the module note.
    pitch: PitchFx,

    echo_on: bool,
    echo_lines: [DelayLine; 2],
    echo_tone: [OnePole; 2],
    echo_floor: [OnePole; 2],
    /// The echo's current length, in samples, gliding to the tempo's.
    echo_time: f64,
    /// ⛔⛔ **How many samples in a row the echo has read AND written nothing
    /// above [`TAIL_FLOOR`]** — CRR-3, carried across blocks.
    ///
    /// ▶ The echo used to leave the path after one quiet BLOCK of what it
    /// read. Repeats sit a dotted eighth apart, so with material that ends in
    /// digital silence the read went quiet between two repeats while the lines
    /// still held the next one — and the next `engage` emptied them: the rest
    /// of the tail, thrown away. ⚠ So the question is what the lines HOLD, and
    /// it is answered by this: quiet for longer than the read head reaches
    /// back means nothing in them can come out again.
    echo_quiet: usize,
    /// ⛔ **The echo lines have been written since they were last emptied** —
    /// CRR-4. See [`StripFx::engage`].
    echo_dirty: bool,

    room_on: bool,
    room_tank: Fdn,
    room_floor: [OnePole; 2],
    /// ⛔ The room's tank has run since it was last emptied — CRR-4.
    room_dirty: bool,

    heat_on: bool,
    heat: [Shaper; 2],
    /// ⛔ Heat's dry side, lagged to meet the shaper's half sample — CRR-6. See
    /// [`Lag`].
    heat_lag: [Lag; 2],
    /// ⛔ **What Heat is made of** (TASK-864) — see [`Character`]. Chosen off
    /// the audio thread, where its engine is built.
    character: Character,
    /// ⛔ **The device whose engine the Heat knob drives** — Tape's, Tube's or
    /// Clip's, built when that character is chosen and at no other time, so a
    /// strip on Heat or Soft holds none of its memory. ⚠ While it is here the
    /// strip is as late as it is, and every block goes through it: at Heat
    /// zero it passes its own dry side, late by the same amount, so the
    /// latency the graph was told never moves under a knob.
    engine: Option<Box<dyn StockDevice>>,
    /// The Heat the engine was last voiced at; `NAN` before its first.
    engine_heat: f64,
    /// ⛔ The sound ahead of the engine, as late as the engine is — what Heat
    /// at zero passes, and what the engine fades in against. The one shared
    /// [`DryPath`], sized when the character is chosen.
    engine_dry: [DryPath; 2],
    /// How much of the engine is heard, `0.0 ..= 1.0`, where the last chunk
    /// left it — see [`ENGINE_FADE_IN`].
    engine_blend: f64,
    /// The longest block the engine was built for.
    max_block: usize,

    /// Whether each band is in the path.
    eq_on: [bool; 3],
    /// `[channel][band]`.
    eq: [[Svf; 3]; 2],
    /// The gain each band's coefficients were last computed for.
    eq_built: [f64; 3],
    /// Samples until the coefficients are next brought up to the glide.
    eq_countdown: u32,

    /// ⛔ **Handscore's Granular** (TASK-423) — the core `Wavelyne Granular Wash` runs.
    granular: Granular,
    /// The project seed it was last seeded from — `None` until its first
    /// block, so a strip's own salt is in the very first grain.
    granular_seeded: Option<u64>,
    /// ⛔ Mixed into the seed so two strips scatter differently, as Handscore
    /// seeded each strip from the project and the strip.
    granular_salt: u64,
    /// ⛔ Granular is in the path (its knob off zero).
    granular_on: bool,
    /// ⛔ The core holds something — its ring has listened or its wet side has
    /// run — since it was last emptied, so a reset empties it then, and only
    /// then (CRR-4's rule).
    granular_dirty: bool,
    /// ⛔ A [`StockDevice::reset`] asked Granular to forget what it heard —
    /// done at the next block, once, before the core hears it (425.2, DR4).
    granular_forget: bool,
    /// The lanes, carried to the core and back.
    granular_lanes: Narrowed,

    /// ⛔ **The strip compressor** (TASK-423) is in the path.
    compressor_on: bool,
    /// Its detector's 20 Hz high-pass, per channel.
    compressor_high_pass: [Svf; 2],
    /// What it measures — `Hybrid`, as Handscore's (`Wavelyne Compressor`'s)
    /// RMS body with peak safety.
    compressor_follower: Follower,
    /// The deepest gain reduction of the last block, dB (zero or negative).
    compressor_reduction_db: f64,
    /// ⛔ **What it is compressing** (TASK-867): the source its detector, its
    /// high-pass and its times were last set for — see [`Source`].
    compressor_source: Source,
    /// How that source's attack and release follow their knobs.
    compressor_times: (f64, f64),
    /// ⛔ That source's knee, its threshold's offset and its share of the
    /// ratio ([`VOICE_KNEE`], [`VOICE_OFFSET`], [`VOICE_RATIO`]), each gliding
    /// to it as a knob does, so a source chosen mid-reduction steps nothing.
    compressor_voice: [Glide; 3],

    /// ⛔ **Tame's engine** (TASK-867): `Wavelyne Resonance`, built when the
    /// strip is given a Tame off zero and at no other time, so a strip that
    /// never tamed holds none of its memory (TASK-679D's rule). ⚠ While it is
    /// here the strip is as late as it is, whatever the knob does: at zero it
    /// passes its own dry side, late by the same amount.
    tame: Option<Box<dyn StockDevice>>,
    /// The Tame that engine was last voiced at; `NAN` before its first.
    tame_at: f64,
    /// ⛔ The sound ahead of that engine, as late as it is — what Tame at zero
    /// passes, and what the engine fades in against.
    tame_dry: [DryPath; 2],
    /// How much of the engine is heard, `0.0 ..= 1.0`, where the last chunk
    /// left it — see [`TAME_FADE_IN`].
    tame_blend: f64,
    /// ⛔ The engine has gone unfed while Tame sat at zero, so what it holds is
    /// not the strip's last frames: it starts from empty when Tame next moves.
    tame_cold: bool,
    /// ⛔ How many frames the engine must still be fed before it is heard: as
    /// many as it is late after it starts from empty mid-stream, when what it
    /// hands back first is its own silence and not the part.
    tame_warming: usize,

    /// ⚠ How many times [`StripFx::engage`] has emptied a stage's buffers on
    /// the audio thread — for the test that holds it to the ones that hold
    /// something (CRR-4).
    #[cfg(test)]
    clears: u32,
}

impl StripFx {
    /// ⛔ **A strip at rest, at `sample_rate`.** Allocates — off the audio
    /// thread, always.
    ///
    /// ⚠ `max_block` is what a character's engine is built for (TASK-864); no
    /// stage of the strip's own holds a block's worth of anything.
    #[must_use]
    pub fn new(sample_rate: f64, max_block: usize) -> Self {
        Self::at(sanitise_rate(sample_rate), max_block)
    }

    /// ⛔ **The same, as the rack holds it** — the strip's one construction
    /// site, beside the device it builds.
    #[must_use]
    pub fn boxed(sample_rate: f64, max_block: usize) -> Box<dyn StockDevice> {
        Box::new(Self::new(sample_rate, max_block))
    }

    /// Everything sized for `sample_rate`, every knob at zero.
    fn at(sample_rate: f64, max_block: usize) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let echo_reserve = (MAX_ECHO_SECONDS * sample_rate).ceil() as usize + 8;
        let mut tank = Fdn::new(sample_rate);
        tank.set_decay(ROOM_DECAY_SECONDS, sample_rate);
        tank.set_damping(ROOM_DAMPING_HZ, sample_rate);
        let echo_lines = [DelayLine::new(echo_reserve), DelayLine::new(echo_reserve)];
        // ⛔⛔ **THE BIG BUFFERS ARE LEFT UNTOUCHED UNTIL A STAGE USES THEM** —
        // CRR-4, and the fix review's FR-7. ▶ A `vec![0.0; n]` this size comes
        // back as demand-zero pages; the old first engage emptied all of them at
        // once, in the callback — about a thousand page faults and a
        // several-megabyte memset at 192 kHz. `engage` now empties only a stage
        // that has run (`*_dirty`), so a fresh strip's first engage writes
        // nothing, and processing touches the lines one sample at a time — a page
        // fault every few blocks, never a burst. ⚠ Writing them up front instead
        // would commit ~2.7 MiB per strip at 48 kHz (~10.5 MiB at 192 kHz) for an
        // EQ-only strip, and touched strips now stay in the plan (CRR-1).
        #[allow(clippy::cast_possible_truncation)]
        let pitch = PitchFx::new(sample_rate as f32);
        Self {
            sample_rate,
            glide: coefficient(GLIDE_SECONDS, sample_rate),
            time_glide: coefficient(ECHO_TIME_GLIDE_SECONDS, sample_rate),
            knobs: [Glide::default(); KNOBS],
            pitch,
            echo_on: false,
            echo_lines,
            echo_tone: [OnePole::new(ECHO_TONE_HZ.1, sample_rate); 2],
            echo_floor: [OnePole::new(ECHO_TONE_HZ.0, sample_rate); 2],
            echo_time: echo_samples(120.0, sample_rate),
            echo_quiet: 0,
            echo_dirty: false,
            room_on: false,
            room_tank: tank,
            room_floor: [OnePole::new(ROOM_HIGH_PASS_HZ, sample_rate); 2],
            room_dirty: false,
            heat_on: false,
            heat: [Shaper::new(Character::Heat.curve()); 2],
            heat_lag: [Lag::default(); 2],
            character: Character::Heat,
            engine: None,
            engine_heat: f64::NAN,
            engine_dry: [DryPath::default(), DryPath::default()],
            engine_blend: 0.0,
            max_block,
            eq_on: [false; 3],
            eq: [[Svf::default(); 3]; 2],
            eq_built: [f64::NAN; 3],
            eq_countdown: 0,
            #[allow(clippy::cast_possible_truncation)]
            granular: Granular::new(sample_rate as f32, seed_for(0)),
            granular_seeded: None,
            granular_salt: 0,
            granular_on: false,
            // ⚠ A fresh core is empty already: nothing to forget.
            granular_dirty: false,
            granular_forget: false,
            granular_lanes: Narrowed::new(),
            compressor_on: false,
            compressor_high_pass: [Svf::new(
                Band::high_pass(COMPRESSOR_SIDECHAIN_HZ, core::f64::consts::FRAC_1_SQRT_2),
                sample_rate,
            ); 2],
            compressor_follower: Follower::new(GENERAL.detection, 0.01, 0.15, sample_rate),
            compressor_reduction_db: 0.0,
            compressor_source: Source::General,
            compressor_times: (GENERAL.attack, GENERAL.release),
            compressor_voice: [
                Glide {
                    value: GENERAL.knee_db,
                    target: GENERAL.knee_db,
                },
                Glide {
                    value: GENERAL.threshold_offset_db,
                    target: GENERAL.threshold_offset_db,
                },
                Glide {
                    value: GENERAL.ratio,
                    target: GENERAL.ratio,
                },
            ],
            tame: None,
            tame_at: f64::NAN,
            tame_dry: [DryPath::default(), DryPath::default()],
            tame_blend: 0.0,
            tame_cold: false,
            tame_warming: 0,
            #[cfg(test)]
            clears: 0,
        }
    }

    /// ⛔ **A strip whose Granular scatters its own way** — `salt` (the
    /// channel) mixed into the project's seed, as Handscore seeded each strip.
    /// Allocates — off the audio thread, always.
    #[must_use]
    pub fn boxed_for(sample_rate: f64, max_block: usize, salt: u64) -> Box<dyn StockDevice> {
        let mut strip = Self::new(sample_rate, max_block);
        strip.granular_salt = salt;
        Box::new(strip)
    }

    /// The core's seed for the project seeded `project`, on this strip.
    fn granular_seed(&self, project: u64) -> u64 {
        crate::rng::vary(seed_for(project), self.granular_salt)
    }

    /// ⛔ **Nothing is running and nothing will** — every knob at rest and every
    /// stage out of the path. The block is left exactly as it arrived. ⚠
    /// Granular's ring still listens to it (425.2, DR4): read, never written.
    ///
    /// ⚠ Never with a character's engine (TASK-864) or Tame's (TASK-867): the
    /// strip is as late as the engine is, so every block goes through it.
    fn idle(&self) -> bool {
        self.engine.is_none()
            && self.tame.is_none()
            && self.knobs[..EFFECT_KNOBS].iter().all(|knob| knob.at_rest())
            && !compressor_switched_on(self.knobs[COMPRESSOR_ON].target)
            && !self.compressor_on
            && !self.granular_on
            && self.pitch.is_idle()
            && !self.echo_on
            && !self.room_on
            && !self.heat_on
            && self.eq_on.iter().all(|on| !on)
    }

    /// The band a knob position describes.
    fn band(index: usize, gain_db: f64) -> Band {
        match index {
            0 => Band::low_shelf(LOW_HZ, core::f64::consts::FRAC_1_SQRT_2, gain_db),
            1 => Band::bell(MID_HZ, MID_Q, gain_db),
            _ => Band::high_shelf(HIGH_HZ, core::f64::consts::FRAC_1_SQRT_2, gain_db),
        }
    }

    /// ⚠ Brings every band in the path up to its glide — once per
    /// [`EQ_RECOMPUTE_EVERY`] samples, because a coefficient is a `tan` and a
    /// `powf`.
    fn retune_eq(&mut self) {
        for band in 0..3 {
            if !self.eq_on[band] {
                continue;
            }
            let gain = self.knobs[LOW + band].value;
            if gain.to_bits() == self.eq_built[band].to_bits() {
                continue;
            }
            let coefficients = Self::band(band, gain).coefficients(self.sample_rate);
            for channel in &mut self.eq {
                channel[band].set_coefficients(coefficients);
            }
            self.eq_built[band] = gain;
        }
    }

    /// One frame through every stage that is in the path. ⚠ `room_peak` is the
    /// loudest the room's tail came out this block, for `disengage`.
    ///
    /// ⚠ The strip's own path: Heat, or Soft, inline. With a character's engine
    /// (TASK-864) the block goes through [`Self::through_engine`] instead, which
    /// runs the same three parts either side of that device.
    #[inline]
    fn frame(&mut self, input: [f64; 2], echo_target: f64, room_peak: &mut f64) -> [f64; 2] {
        // ⚠ The effect knobs only: the compressor's settings glide in its own
        // stage, while it is in the path (TASK-423).
        let values = self.step_knobs(LOW..EFFECT_KNOBS);
        let mut x = [sane(input[0]), sane(input[1])];
        self.before_heat(&mut x, &values, echo_target, room_peak);
        self.heat_stage(&mut x, values[HEAT]);
        self.tone(&mut x);
        x
    }

    /// ⛔ **The effect knobs in `range`, each stepped once along its glide** —
    /// where each stands this sample, by its index.
    #[inline]
    fn step_knobs(&mut self, range: core::ops::Range<usize>) -> [f64; KNOBS] {
        let glide = self.glide;
        let mut values = [0.0; KNOBS];
        for (value, knob) in values[range.clone()]
            .iter_mut()
            .zip(self.knobs[range].iter_mut())
        {
            *value = knob.step(glide);
        }
        values
    }

    /// Pitch Mod, Echo and Room: everything ahead of Heat, on one frame.
    #[inline]
    fn before_heat(
        &mut self,
        x: &mut [f64; 2],
        values: &[f64; KNOBS],
        echo_target: f64,
        room_peak: &mut f64,
    ) {
        // ── Pitch Mod ────────────────────────────────────────────────────
        // ⚠ Skipped outright at rest: `PitchFx` would hand the pair back
        // untouched, but only after a round trip through `f32`.
        let pitch_target = self.knobs[PITCH_MOD].target;
        if pitch_target != 0.0 || !self.pitch.is_idle() {
            #[allow(clippy::cast_possible_truncation)]
            let (left, right) = self
                .pitch
                .process(x[0] as f32, x[1] as f32, pitch_target as f32);
            *x = [f64::from(left), f64::from(right)];
        }

        // ── Echo — a ping-pong send ──────────────────────────────────────
        if self.echo_on {
            let send = values[ECHO];
            self.echo_time += (echo_target - self.echo_time) * self.time_glide;
            let feedback = send.mul_add(ECHO_FEEDBACK.1, ECHO_FEEDBACK.0);
            let heard = [
                self.echo_lines[0].read(self.echo_time),
                self.echo_lines[1].read(self.echo_time),
            ];
            let mut returned = [0.0; 2];
            for side in 0..2 {
                let dark = self.echo_tone[side].process(heard[side]);
                returned[side] = dark - self.echo_floor[side].process(dark);
            }
            // ⚠ In on the left, back across to the right and home again:
            // the repeats walk across the image rather than sitting on it.
            let fed = 0.5 * (x[0] + x[1]) * send;
            let written = [
                flush_denormal(feedback.mul_add(returned[1], fed)),
                flush_denormal(feedback * returned[0]),
            ];
            self.echo_lines[0].write(written[0]);
            self.echo_lines[1].write(written[1]);
            // ⛔ CRR-3: what went IN counts as much as what came out — see
            // `echo_quiet`.
            let loudest = heard[0]
                .abs()
                .max(heard[1].abs())
                .max(written[0].abs())
                .max(written[1].abs());
            self.echo_quiet = if loudest < TAIL_FLOOR {
                self.echo_quiet.saturating_add(1)
            } else {
                0
            };
            for side in 0..2 {
                x[side] = heard[side].mul_add(ECHO_LEVEL, x[side]);
            }
        }

        // ── Room — a send into the tank ──────────────────────────────────
        if self.room_on {
            let send = values[ROOM];
            let mut fed = [0.0; 2];
            for side in 0..2 {
                let bright = x[side] - self.room_floor[side].process(x[side]);
                fed[side] = bright * send;
            }
            let tail = self.room_tank.process(fed, 0.0, 0.0);
            for side in 0..2 {
                *room_peak = room_peak.max(tail[side].abs());
                x[side] = tail[side].mul_add(ROOM_LEVEL, x[side]);
            }
        }
    }

    /// ⛔ **Heat, inline, on one frame** — the strip's own drive, or Soft
    /// (TASK-864): the same stage on the shaper's cubic knee. ⚠ Tape, Tube and
    /// Clip never come here: their device takes the whole block
    /// ([`Self::through_engine`]).
    #[inline]
    fn heat_stage(&mut self, x: &mut [f64; 2], heat: f64) {
        // ── Heat ─────────────────────────────────────────────────────────
        if self.heat_on {
            let character = self.character;
            let drive = heat.mul_add(9.0, 1.0);
            let blend = (heat / HEAT_FADE_IN).min(1.0);
            // ⛔ CRR-6: the dry side is as late as the shaper's half sample in
            // proportion to how much of the shaper is heard — see `Lag`.
            let lag = 0.5 * blend;
            for ((shaper, dry), sample) in self
                .heat
                .iter_mut()
                .zip(self.heat_lag.iter_mut())
                .zip(x.iter_mut())
            {
                // ⚠ Run every sample the stage is in, heard or not, so the
                // knob coming back under its first tenth finds it warm.
                let late = dry.process(*sample, lag);
                let hot = match character {
                    // ⛔ TASK-864: the cubic run under its ceiling and scaled
                    // back, so its slope and its top are Heat's — see
                    // [`SOFT_CEILING`].
                    Character::Soft => {
                        shaper.process(drive * SOFT_CEILING * *sample) / SOFT_CEILING / (1.0 + heat)
                    }
                    // ⚠ The expression this stage always used: Heat renders
                    // the bits it always did.
                    _ => shaper.process(drive * *sample) / (1.0 + heat),
                };
                *sample = if blend < 1.0 {
                    blend.mul_add(hot - late, late)
                } else {
                    // ⚠ Fully in, the dry side is not heard: the expression
                    // this stage always used, so a Heat held at or above its
                    // first tenth renders the bits it always did.
                    blend.mul_add(hot - *sample, *sample)
                };
            }
        }
    }

    /// Low, Mid and High: the tone section after Heat, on one frame.
    #[inline]
    fn tone(&mut self, x: &mut [f64; 2]) {
        // ── Low, Mid, High ───────────────────────────────────────────────
        if self.eq_on.iter().any(|on| *on) {
            if self.eq_countdown == 0 {
                self.retune_eq();
                self.eq_countdown = EQ_RECOMPUTE_EVERY;
            }
            self.eq_countdown -= 1;
            for (side, channel) in self.eq.iter_mut().enumerate() {
                for (band, filter) in channel.iter_mut().enumerate() {
                    if self.eq_on[band] {
                        x[side] = filter.process(x[side]);
                    }
                }
            }
        }
    }

    /// ⛔⛔ **THE BLOCK THROUGH A CHARACTER'S ENGINE** — TASK-864: Pitch Mod,
    /// Echo and Room a frame at a time, then the device (a device works in
    /// blocks, with its oversampler's memory between them), then the tone
    /// section a frame at a time. The same three parts [`Self::frame`] runs, in
    /// the same order, with the device where Heat sits.
    ///
    /// ⚠ **[`ENGINE_CHUNK`] frames at a time**, the device told where Heat's
    /// glide stands before each, so a turned knob reaches it in small steps.
    ///
    /// ⚠ **Faded in against the dry sound, as late as the device is**
    /// ([`ENGINE_FADE_IN`]): at Heat zero the strip passes what came in, to the
    /// bit, late by the latency it declared; past the knob's first notch it
    /// passes the device alone, to the bit.
    ///
    /// ⚠ Each knob still steps once a sample: the ones ahead of the device in
    /// the first pass, the tone section's in the last.
    fn through_engine(
        &mut self,
        engine: &mut dyn StockDevice,
        block: &mut Block<'_>,
        echo_target: f64,
        room_peak: &mut f64,
    ) {
        let context = block.context;
        let [left, right] = &mut block.lanes;
        for (left, right) in left
            .chunks_mut(ENGINE_CHUNK)
            .zip(right.chunks_mut(ENGINE_CHUNK))
        {
            let mut dry = [[0.0_f64; ENGINE_CHUNK]; 2];
            for (at, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
                let values = self.step_knobs(ROOM..EFFECT_KNOBS);
                let mut x = [sane(*l), sane(*r)];
                self.before_heat(&mut x, &values, echo_target, room_peak);
                *l = x[0];
                *r = x[1];
                dry[0][at] = self.engine_dry[0].tick(x[0]);
                dry[1][at] = self.engine_dry[1].tick(x[1]);
            }
            let heat = self.knobs[HEAT].value;
            self.voice(engine, heat);
            #[allow(clippy::cast_precision_loss)]
            let frames = left.len().max(1) as f64;
            let mut chunk = Block {
                lanes: [&mut *left, &mut *right],
                notes: &[],
                context,
            };
            engine.process(&mut chunk);
            // ⚠ A straight line from where the last chunk left the blend to
            // where Heat puts it now: never a step.
            let arrives = (heat / ENGINE_FADE_IN).min(1.0);
            let step = (arrives - self.engine_blend) / frames;
            for (at, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
                let _ = self.step_knobs(LOW..ROOM);
                self.engine_blend += step;
                let blend = self.engine_blend;
                let mut x = [sane(*l), sane(*r)];
                for (side, sample) in x.iter_mut().enumerate() {
                    // ⚠ All of one side is that side's own bits, never a sum.
                    if blend <= 0.0 {
                        *sample = dry[side][at];
                    } else if blend < 1.0 {
                        *sample = blend.mul_add(*sample - dry[side][at], dry[side][at]);
                    }
                }
                self.tone(&mut x);
                *l = x[0];
                *r = x[1];
            }
            // ⚠ Where it was going, exactly: the line's last step is a sum.
            self.engine_blend = arrives;
        }
    }

    /// ⛔ **Where Heat stands, told to the engine** (TASK-864): the controls its
    /// character's voicing names, each a clamp and a store in the device — this
    /// runs on the audio thread. ⚠ Only when Heat has moved.
    fn voice(&mut self, engine: &mut dyn StockDevice, heat: f64) {
        if heat.to_bits() == self.engine_heat.to_bits() {
            return;
        }
        if let Some(voicing) = self.character.voicing(heat) {
            for (index, value) in voicing {
                engine.set_param(index, value);
            }
        }
        self.engine_heat = heat;
    }

    /// ⛔⛔ **HEAT'S CHARACTER, CHOSEN — OFF THE AUDIO THREAD, ALWAYS** (TASK-864).
    /// It allocates: Tape, Tube and Clip build their device here, at Heat zero
    /// and settled there, with a dry path as late as the device is.
    /// ⚠ The graph never moves this control on a running strip
    /// ([`StockDevice::param_is_realtime`]): a change builds the strip fresh,
    /// as a quality switch does on a device, so a strip on Heat or Soft never
    /// holds an engine's memory (TASK-679D's rule).
    fn choose(&mut self, character: Character) {
        self.character = character;
        self.heat = [Shaper::new(character.curve()); 2];
        self.heat_on = false;
        self.engine = character.device().and_then(|type_id| {
            crate::registry::build_with(
                type_id,
                &character.voicing(0.0)?,
                self.sample_rate,
                self.max_block.max(ENGINE_CHUNK),
            )
        });
        self.engine_heat = 0.0;
        self.engine_blend = 0.0;
        let late = self
            .engine
            .as_ref()
            .map_or(0, |engine| engine.latency_samples() as usize);
        self.engine_dry = [DryPath::delayed(late), DryPath::delayed(late)];
    }

    /// ⛔ **Brings stages into the path whose knob has moved off zero**, each
    /// starting clean. Once per block, before it.
    ///
    /// ⛔⛔ **CRR-4 — A STAGE'S BIG BUFFERS ARE EMPTIED HERE ONLY IF SOMETHING
    /// WAS WRITTEN INTO THEM SINCE THEY WERE LAST EMPTY.** ▶ This runs in the
    /// callback, and the echo lines and the room's tank are megabytes at high
    /// rates. Every engage used to empty them — including the first engage of
    /// a strip built a moment ago, whose buffers had never been written, which
    /// is the commonest engage there is. ⚠ A fresh strip is clean (and its
    /// pages already touched, off the thread — see `at`), so its first engage
    /// empties nothing; a stage that has run (`echo_dirty`, `room_dirty`) is
    /// emptied once as it comes back. The small filters are reset every time:
    /// they cost nothing.
    fn engage(&mut self, echo_target: f64, first: [f64; 2]) {
        if !self.echo_on && !self.knobs[ECHO].at_rest() {
            if self.echo_dirty {
                for line in &mut self.echo_lines {
                    line.reset();
                }
                self.echo_dirty = false;
                #[cfg(test)]
                {
                    self.clears += 1;
                }
            }
            for filter in self.echo_tone.iter_mut().chain(self.echo_floor.iter_mut()) {
                filter.reset();
            }
            self.echo_time = echo_target;
            self.echo_quiet = 0;
            self.echo_on = true;
        }
        if !self.room_on && !self.knobs[ROOM].at_rest() {
            if self.room_dirty {
                self.room_tank.reset();
                self.room_dirty = false;
                #[cfg(test)]
                {
                    self.clears += 1;
                }
            }
            for filter in &mut self.room_floor {
                filter.reset();
            }
            self.room_on = true;
        }
        // ⚠ The inline stage: with a character's engine (TASK-864) the device
        // is Heat, and it is never out of the path.
        if self.engine.is_none() && !self.heat_on && !self.knobs[HEAT].at_rest() {
            // ⚠ Primed where the signal already is, so the anti-aliasing's
            // first difference quotient is not a jump from silence — and the
            // dry side's lag (CRR-6) for the same reason. ⚠ Soft's shaper runs
            // under its ceiling (`heat_stage`), so it is primed there.
            let mut drive = self.knobs[HEAT].value.mul_add(9.0, 1.0);
            if self.character == Character::Soft {
                drive *= SOFT_CEILING;
            }
            for ((shaper, dry), sample) in self
                .heat
                .iter_mut()
                .zip(self.heat_lag.iter_mut())
                .zip(first)
            {
                let sample = sane(sample);
                shaper.prime(drive * sample);
                dry.prime(sample);
            }
            self.heat_on = true;
        }
        for band in 0..3 {
            if !self.eq_on[band] && !self.knobs[LOW + band].at_rest() {
                for channel in &mut self.eq {
                    channel[band].reset();
                }
                self.eq_built[band] = f64::NAN;
                self.eq_on[band] = true;
                self.eq_countdown = 0;
            }
        }
        // ⛔ TASK-423: the compressor switched on starts from rest — nothing
        // heard, nothing taken off. ⚠ 425.2 (DR6): and it fades in over its
        // switch's glide, makeup and all (`compressor_block`) — unless it was
        // built settled on, which is a render that starts with it in.
        if !self.compressor_on && compressor_switched_on(self.knobs[COMPRESSOR_ON].target) {
            for filter in &mut self.compressor_high_pass {
                filter.reset();
            }
            self.compressor_follower.reset();
            // ⛔ TASK-867: and at its source, with nothing left to glide.
            self.source_compressor(true);
            self.compressor_on = true;
        }
        // ⛔⛔ 425.2 (DR4): **Granular coming back KEEPS what it heard.** It
        // has listened while it was out (`granular_listen`), so its grains read
        // the strip's last seconds at once, as `Wavelyne Granular Wash`'s do. ▶ It used
        // to be emptied here, having never been written at 0: turned up, it
        // read seconds of silence and the part all but dropped out. ⚠ Nothing
        // stale comes back: listening empties its wet side as it goes quiet
        // (R2-5), and its ring is the strip's own recent past.
        if !self.granular_on && self.knobs[GRANULAR].target != 0.0 {
            // ⛔⛔ 425.2: **turned up while the strip plays, it glides in from
            // 0** — the core's own 30 ms, as `Wavelyne Granular Wash`'s does. ▶ A core
            // that has listened is at rest at 0 already. One in a strip placed
            // a moment ago has not, and starts where its knob is on its first
            // block — right for a render that begins with the knob up (built,
            // loaded, settled: the knob has arrived), and a click for a strip
            // placed by a turn: at full, the dry went in one sample. A knob
            // still on its way is a turn.
            let knob = self.knobs[GRANULAR];
            if knob.value != knob.target {
                self.granular.start_at_rest();
            }
            self.granular_on = true;
        }
    }

    /// ⛔ **Takes out of the path every stage whose knob is at rest and whose
    /// tail is over.** Once per block, after it.
    fn disengage(&mut self, echo_target: f64, room_peak: f64) {
        if self.echo_on && self.knobs[ECHO].at_rest() && self.echo_holds_nothing(echo_target) {
            self.echo_on = false;
        }
        if self.room_on && self.knobs[ROOM].at_rest() && room_peak < TAIL_FLOOR {
            self.room_on = false;
        }
        if self.heat_on && self.knobs[HEAT].at_rest() {
            self.heat_on = false;
        }
        for band in 0..3 {
            if self.eq_on[band] && self.knobs[LOW + band].at_rest() {
                self.eq_on[band] = false;
            }
        }
        // ⛔ 425.2: out once the core has glided to 0, not the moment the knob
        // reads 0 — so the wash fades over the glide rather than being cut.
        if self.granular_on && self.knobs[GRANULAR].target == 0.0 && self.granular.is_resting() {
            self.granular_on = false;
        }
        // ⛔ 425.2 (DR6): out once its crossfade has landed at 0, not the
        // moment the switch reads off — switched off mid-reduction, its gain
        // glides home rather than snapping there in one sample.
        if self.compressor_on && self.knobs[COMPRESSOR_ON].at_rest() {
            self.compressor_on = false;
            self.compressor_reduction_db = 0.0;
        }
    }

    /// ⛔ **Granular, over the block** (TASK-423) — after the EQ, Handscore's
    /// order. ⛔ **At 0, its glide landed, it is out of the path** — the
    /// strip's own bits pass — **and it listens** (425.2, DR4): its ring is
    /// written from what it would have heard, as Handscore's core at 0 and
    /// `Wavelyne Granular Wash`'s are, so turned up it reads the strip's last seconds
    /// at once. ⚠ That listening is a ring write a block on every strip in the
    /// plan, and the ring's pages (4 s a channel, `f32`: about 1.5 MiB at
    /// 48 kHz) are touched as it fills.
    fn granular_block(&mut self, left: &mut [f64], right: &mut [f64], seed: u64) {
        // ⚠ Turned to 0, it stays in the path while the core glides there
        // (425.2: it used to leave that very block, the wash cut to the dry
        // in one sample). Once the core has landed it is out: the core at 0
        // would hand the pair back untouched, and the narrowing would not.
        if !self.granular_on || (self.knobs[GRANULAR].target == 0.0 && self.granular.is_resting()) {
            self.granular_listen(left, right);
            return;
        }
        self.granular_dirty = true;
        if self.granular_seeded != Some(seed) {
            self.granular_seeded = Some(seed);
            let mixed = self.granular_seed(seed);
            self.granular.reseed(mixed);
        }
        #[allow(clippy::cast_possible_truncation)]
        let amount = self.knobs[GRANULAR].target as f32;
        let granular = &mut self.granular;
        self.granular_lanes.run(left, right, |left, right| {
            granular.process(amount, left, right)
        });
    }

    /// ⛔ **Granular out of the path, listening** (425.2, DR4) — the block
    /// read, never written. See [`Self::granular_block`].
    fn granular_listen(&mut self, left: &[f64], right: &[f64]) {
        if left.is_empty() {
            return;
        }
        self.granular.listen(left, right);
        self.granular_dirty = true;
    }

    /// ⛔ **A reset's forgetting** (425.2, DR4), at the block after it, before
    /// the core hears anything, and only if it holds something (CRR-4's rule)
    /// — a reset is for a transport stop or a preset recall, and what was
    /// heard before it is not the recent past.
    ///
    /// ⛔⛔ 425.2's fix review (DR4'): **forgotten, not emptied**
    /// ([`Granular::forget`]). ▶ Listening holds something every block, so
    /// emptying the core here memset its 4 s ring (1.5–6 MiB) in the callback
    /// after every reset of every placed strip, Granular turned or not. ⚠ The
    /// ring is emptied only as the grains could read it — by a strip that turns
    /// Granular within 4 s of the reset, and only the part not heard since —
    /// so every sample out is the one an emptied core gives.
    fn granular_forget_if_reset(&mut self) {
        if !self.granular_forget {
            return;
        }
        self.granular_forget = false;
        if self.granular_dirty {
            let seed = self.granular_seed(self.granular_seeded.unwrap_or(0));
            self.granular.forget(seed);
            self.granular_dirty = false;
        }
    }

    /// ⛔ **The strip compressor, over the block** (TASK-423): one detector
    /// linked across the pair, each channel high-passed before it is
    /// rectified, the gain computer's quadratic knee, the makeup after.
    ///
    /// ⛔⛔ 425.2 (DR6): **switched in and out over its switch's glide** — the
    /// strip's ~30 ms. ▶ Switched off mid-reduction its gain went home to
    /// unity in one sample, and switched on its makeup arrived in one: each a
    /// click. ⚠ Fully in, it is the expression it always was, so a compressor
    /// held on renders the bits it always did; fully out, it leaves the path
    /// (`disengage`).
    ///
    /// ⛔ TASK-867: **by its source** ([`Source`]). ⚠ General's numbers are the
    /// ones this was written with — times by one, the same knee, nothing added
    /// to the threshold and the whole of the ratio — so a compressor on General
    /// renders the bits it always did.
    fn compressor_block(&mut self, left: &mut [f64], right: &mut [f64]) {
        self.source_compressor(false);
        let (attack, release) = self.compressor_times;
        // ⚠ Times one is the same bits.
        let attack_s = self.knobs[COMPRESSOR_ATTACK].target / 1_000.0 * attack;
        let release_s = self.knobs[COMPRESSOR_RELEASE].target / 1_000.0 * release;
        self.compressor_follower
            .set_times(attack_s, release_s, self.sample_rate);
        let glide = self.glide;
        let mut deepest = 0.0_f64;
        // ⚠ While it fades, the light reads the reduction as heard: the
        // smallest blended gain of the block.
        let mut faded_least = 1.0_f64;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let threshold = self.knobs[COMPRESSOR_THRESHOLD].step(glide);
            let ratio = self.knobs[COMPRESSOR_RATIO].step(glide);
            let makeup = self.knobs[COMPRESSOR_MAKEUP].step(glide);
            let mix = self.knobs[COMPRESSOR_ON].step(glide);
            let sensed = self.compressor_high_pass[0]
                .process(*l)
                .abs()
                .max(self.compressor_high_pass[1].process(*r).abs());
            let level_db = crate::level::to_db(self.compressor_follower.process(sensed));
            let knee = self.compressor_voice[VOICE_KNEE].step(glide);
            let offset = self.compressor_voice[VOICE_OFFSET].step(glide);
            let share = self.compressor_voice[VOICE_RATIO].step(glide);
            // ⚠ General adds nothing and takes the whole ratio: the knobs' own
            // bits, with no sum made to get there.
            let threshold = if offset == 0.0 {
                threshold
            } else {
                threshold + offset
            };
            let ratio = if share == 1.0 {
                ratio
            } else {
                (ratio - 1.0).mul_add(share, 1.0)
            };
            let reduction = crate::devices::gain_reduction_db(level_db, threshold, ratio, knee);
            let total = reduction + makeup;
            if mix == 1.0 {
                deepest = deepest.min(reduction);
                // ⚠ Nothing taken off and no makeup is unity exactly — no
                // `powf`.
                if total != 0.0 {
                    let gain = crate::level::from_db(total);
                    *l *= gain;
                    *r *= gain;
                }
            } else {
                // ⚠ Unity and the compressor's gain, blended: at a mix of 0
                // exactly unity, so a fade that has landed moves no sample.
                let taken = mix.mul_add(crate::level::from_db(reduction) - 1.0, 1.0);
                faded_least = faded_least.min(taken);
                let gain = mix.mul_add(crate::level::from_db(total) - 1.0, 1.0);
                *l *= gain;
                *r *= gain;
            }
        }
        if faded_least < 1.0 {
            deepest = deepest.min(crate::level::to_db(faded_least));
        }
        self.compressor_reduction_db = deepest;
    }

    /// ⛔ **The compressor brought to its source** (TASK-867): how it hears,
    /// where its detector is high-passed and how its times follow their knobs,
    /// set once when the source changes — a `tan` and a few stores, what a
    /// turned EQ band costs. ⚠ Its knee, its threshold's offset and its share
    /// of the ratio glide there (`compressor_block`); `land` puts them there
    /// at once, for a compressor coming into the path or a strip settled.
    fn source_compressor(&mut self, land: bool) {
        let source = Source::at(self.knobs[COMPRESSOR_SOURCE].target);
        if source != self.compressor_source {
            let voicing = source.voicing();
            self.compressor_follower.set_detection(voicing.detection);
            let coefficients =
                Band::high_pass(voicing.sidechain_hz, core::f64::consts::FRAC_1_SQRT_2)
                    .coefficients(self.sample_rate);
            for filter in &mut self.compressor_high_pass {
                filter.set_coefficients(coefficients);
            }
            self.compressor_times = (voicing.attack, voicing.release);
            self.compressor_voice[VOICE_KNEE].target = voicing.knee_db;
            self.compressor_voice[VOICE_OFFSET].target = voicing.threshold_offset_db;
            self.compressor_voice[VOICE_RATIO].target = voicing.ratio;
            self.compressor_source = source;
        }
        if land {
            for glide in &mut self.compressor_voice {
                glide.value = glide.target;
            }
        }
    }

    /// ⛔⛔ **TAME'S ENGINE, BUILT — OFF THE AUDIO THREAD, ALWAYS** (TASK-867).
    /// It allocates: `Wavelyne Resonance` as the strip runs it, at zero and
    /// settled there, with a dry path as late as the device is. ⚠ The graph
    /// never makes Tame's first move off zero on a running strip
    /// ([`StockDevice::param_is_realtime`]): it builds the strip fresh, which is
    /// what brings this here.
    fn build_tame(&mut self) {
        self.tame = crate::registry::build_with(
            TAME_DEVICE,
            &crate::devices::strip_voicing::tame(0.0),
            self.sample_rate,
            self.max_block.max(ENGINE_CHUNK),
        );
        self.tame_at = 0.0;
        self.tame_blend = 0.0;
        self.tame_cold = false;
        self.tame_warming = 0;
        let late = self
            .tame
            .as_ref()
            .map_or(0, |engine| engine.latency_samples() as usize);
        self.tame_dry = [DryPath::delayed(late), DryPath::delayed(late)];
    }

    /// ⛔ **Where Tame stands, told to its engine** (TASK-867): the controls
    /// its voicing names, each a clamp and a store in the device — this runs on
    /// the audio thread. ⚠ Only when Tame has moved.
    fn voice_tame(&mut self, engine: &mut dyn StockDevice, tame: f64) {
        if tame.to_bits() == self.tame_at.to_bits() {
            return;
        }
        for (index, value) in crate::devices::strip_voicing::tame(tame) {
            engine.set_param(index, value);
        }
        self.tame_at = tame;
    }

    /// ⛔⛔ **TAME, OVER THE BLOCK** (TASK-867) — `Wavelyne Resonance`'s own
    /// engine, last on the strip, [`ENGINE_CHUNK`] frames at a time so a turned
    /// knob reaches it in small steps.
    ///
    /// ⚠ **Faded in against the dry sound, as late as the device is**
    /// ([`TAME_FADE_IN`]), as a character's engine is: at zero the strip passes
    /// what came in, to the bit, late by the latency it declared; past the
    /// knob's first notch it passes the device alone, to the bit.
    ///
    /// ⛔ **At zero, its fade landed, the device is not run.** It is a spectrum
    /// a frame, and a knob left at zero pays for none of it: the strip passes
    /// its dry side, still as late as it declared. Turned up again the device
    /// starts from empty, and it is heard only once it has been fed as many
    /// frames as it is late (`tame_warming`) — until then what it hands back is
    /// its own silence, not the part, and a fade into that is a dropout.
    fn tame_block(&mut self, engine: &mut dyn StockDevice, block: &mut Block<'_>) {
        let context = block.context;
        let glide = self.glide;
        let [left, right] = &mut block.lanes;
        for (left, right) in left
            .chunks_mut(ENGINE_CHUNK)
            .zip(right.chunks_mut(ENGINE_CHUNK))
        {
            let frames = left.len();
            let mut dry = [[0.0_f64; ENGINE_CHUNK]; 2];
            for (at, (l, r)) in left.iter().zip(right.iter()).enumerate() {
                let _ = self.knobs[TAME].step(glide);
                dry[0][at] = self.tame_dry[0].tick(sane(*l));
                dry[1][at] = self.tame_dry[1].tick(sane(*r));
            }
            if self.knobs[TAME].at_rest() && self.tame_blend == 0.0 {
                left.copy_from_slice(&dry[0][..frames]);
                right.copy_from_slice(&dry[1][..frames]);
                self.tame_cold = true;
                continue;
            }
            if self.tame_cold {
                engine.reset();
                self.tame_cold = false;
                self.tame_warming = engine.latency_samples() as usize;
            }
            let tame = self.knobs[TAME].value;
            self.voice_tame(engine, tame);
            let mut chunk = Block {
                lanes: [&mut *left, &mut *right],
                notes: &[],
                context,
            };
            engine.process(&mut chunk);
            let arrives = if self.tame_warming > 0 {
                0.0
            } else {
                (tame / TAME_FADE_IN).min(1.0)
            };
            self.tame_warming = self.tame_warming.saturating_sub(frames);
            // ⚠ A straight line from where the last chunk left the blend to
            // where Tame puts it now: never a step.
            #[allow(clippy::cast_precision_loss)]
            let step = (arrives - self.tame_blend) / frames.max(1) as f64;
            for (at, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
                self.tame_blend += step;
                let blend = self.tame_blend;
                for (side, sample) in [l, r].into_iter().enumerate() {
                    // ⚠ All of one side is that side's own bits, never a sum.
                    let wet = sane(*sample);
                    *sample = if blend <= 0.0 {
                        dry[side][at]
                    } else if blend < 1.0 {
                        blend.mul_add(wet - dry[side][at], dry[side][at])
                    } else {
                        wet
                    };
                }
            }
            // ⚠ Where it was going, exactly: the line's last step is a sum.
            self.tame_blend = arrives;
        }
    }

    /// ⛔ **Nothing in the echo lines can come out again** — CRR-3: quiet, in
    /// and out, for longer than the read head reaches back.
    ///
    /// ⚠ The reach is the longer of where the head is and where it is gliding
    /// to (a tempo change moves it), plus the Lagrange kernel's few samples
    /// either side. Once the stage is out it is not read at all, and coming
    /// back it is emptied — so nothing past this can be lost.
    fn echo_holds_nothing(&self, echo_target: f64) -> bool {
        let reach = self.echo_time.max(echo_target).ceil() + 8.0;
        #[allow(clippy::cast_precision_loss)]
        let quiet = self.echo_quiet as f64;
        quiet >= reach
    }
}

/// ⚠ A rate the arithmetic can stand — the clamp `Mixer::set_sample_rate`
/// applies, repeated here because this device can be built without a mixer.
fn sanitise_rate(sample_rate: f64) -> f64 {
    if sample_rate.is_finite() {
        sample_rate.clamp(8_000.0, 768_000.0)
    } else {
        48_000.0
    }
}

impl StockDevice for StripFx {
    fn spec(&self) -> &'static DeviceSpec {
        &SPEC
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        // ⚠ Rebuilt whole at the new rate, keeping where the knobs are: a
        // tank, a line and a filter designed at the wrong rate are at the wrong
        // size, length and frequency.
        let (knobs, salt, character) = (self.knobs, self.granular_salt, self.character);
        let tamed = self.tame.is_some();
        *self = Self::at(sanitise_rate(sample_rate), max_block);
        self.knobs = knobs;
        self.granular_salt = salt;
        // ⛔ TASK-864: the character's engine, at the new rate too.
        if character != Character::Heat {
            self.choose(character);
        }
        // ⛔ TASK-867: and Tame's.
        if tamed {
            self.build_tame();
        }
    }

    fn set_param(&mut self, index: usize, value: f64) {
        // ⛔ A clamp and a store — this runs on the audio thread at a swap.
        if let (Some(knob), Some(spec)) = (self.knobs.get_mut(index), PARAMS.get(index)) {
            knob.target = spec.clamp(value);
        }
        // ⛔ TASK-864: all but the character, which the swap never moves
        // (`param_is_realtime`) — it is a choice, so it does not glide, and
        // choosing builds its engine.
        if index == HEAT_CHARACTER {
            let knob = &mut self.knobs[HEAT_CHARACTER];
            knob.value = knob.target;
            let character = Character::at(knob.target);
            if character != self.character {
                self.choose(character);
            }
        }
        // ⛔ TASK-867: Tame's first move off zero builds its engine — a move
        // the swap never makes (`param_is_realtime`), so this is off the audio
        // thread. With the engine here it is the clamp and the store above.
        if index == TAME && self.tame.is_none() && self.knobs[TAME].target > 0.0 {
            self.build_tame();
        }
    }

    fn param_is_realtime(&self, index: usize) -> bool {
        match index {
            // ⛔ TASK-864: Heat's character builds or lets go a device, so the
            // graph moves it by building the strip fresh, off the audio thread.
            HEAT_CHARACTER => false,
            // ⛔ TASK-867: so does Tame's first move off zero. A strip that
            // already has the engine turns it like any knob, down to zero and
            // back, and holds the engine until it is next built.
            TAME => self.tame.is_some(),
            _ => true,
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.knobs.get(index).map_or(0.0, |knob| knob.target)
    }

    fn settle(&mut self) {
        for knob in &mut self.knobs {
            knob.value = knob.target;
        }
        // ⛔ TASK-864: the character's engine arrives where Heat is, too, as
        // much of it heard as Heat says.
        if let Some(mut engine) = self.engine.take() {
            let heat = self.knobs[HEAT].target;
            self.voice(engine.as_mut(), heat);
            engine.settle();
            self.engine = Some(engine);
            self.engine_blend = (heat / ENGINE_FADE_IN).min(1.0);
        }
        // ⛔ TASK-867: the compressor is at its source, and Tame's engine where
        // Tame is, as much of it heard as Tame says.
        self.source_compressor(true);
        if let Some(mut engine) = self.tame.take() {
            let tame = self.knobs[TAME].target;
            self.voice_tame(engine.as_mut(), tame);
            engine.settle();
            self.tame = Some(engine);
            self.tame_blend = (tame / TAME_FADE_IN).min(1.0);
        }
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ Nothing of the strip's own looks ahead: every stage answers the
        // sample it is given in the same sample — Granular and the compressor
        // too (TASK-423), so PDC never moves for them. ⛔ A character's engine
        // (TASK-864) is as late as its device says, whatever the knobs do, and
        // it changes only when the character does, which builds a fresh strip.
        // ⛔ So is Tame's (TASK-867), and it arrives the same way.
        [&self.engine, &self.tame]
            .into_iter()
            .flatten()
            .map(|engine| engine.latency_samples())
            .fold(0, u32::saturating_add)
    }

    fn reduction_db(&self) -> Option<f64> {
        // ⛔ TASK-423: the compressor's, measured — the strip's light. `None`
        // while it is off, which is the truth about a stage out of the path.
        self.compressor_on.then_some(self.compressor_reduction_db)
    }

    fn reset(&mut self) {
        // ⚠ In place, allocating nothing and emptying nothing — a reset may
        // come from anywhere, the audio thread included (SR-2). Every stage is
        // taken out of the path; `engage` empties each one as it comes back,
        // and only the ones that hold something (CRR-4) — it already reset the
        // small filters and primed the shapers, so emptying them here as well
        // was the same megabytes of memset twice. ⚠ `PitchFx` cannot be emptied
        // from outside; it empties itself every time it wakes from rest, which
        // is the same promise.
        self.echo_on = false;
        self.room_on = false;
        self.heat_on = false;
        self.eq_on = [false; 3];
        // ⛔ TASK-864: the character's engine forgets what it held, as the same
        // device does on a chain.
        if let Some(engine) = &mut self.engine {
            engine.reset();
            for dry in &mut self.engine_dry {
                dry.reset();
            }
        }
        // ⛔ TASK-867: and Tame's, with its dry side: both start from empty
        // together, so neither is ahead of the other.
        if let Some(engine) = &mut self.tame {
            engine.reset();
            for dry in &mut self.tame_dry {
                dry.reset();
            }
            self.tame_cold = false;
            self.tame_warming = 0;
        }
        // ⛔ TASK-423: the compressor starts from rest when it is next in the
        // path. ⚠ 425.2 (DR6): its crossfade lands where its switch is — a
        // reset is a fresh start, and a fresh strip starts settled, so a
        // fade cut off here is never resumed from halfway.
        self.compressor_on = false;
        self.compressor_reduction_db = 0.0;
        let switch = &mut self.knobs[COMPRESSOR_ON];
        switch.value = switch.target;
        // ⛔ 425.2 (DR4): Granular forgets what it heard — at the next block,
        // before it hears that, and only if it holds anything
        // (`granular_forget_if_reset`).
        self.granular_on = false;
        self.granular_forget = true;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.granular_forget_if_reset();
        // ⛔⛔ **At rest, the block is not touched** — the bypass is the same
        // bits, not a stage run at unity. ⚠ 425.2 (DR4): Granular's ring
        // still listens to it, which reads it and writes nothing back.
        if self.idle() {
            let [left, right] = &block.lanes;
            self.granular_listen(left, right);
            return;
        }
        let frames = block.frames();
        let echo_target = echo_samples(block.context.tempo_bpm, self.sample_rate);
        let seed = block.context.seed;
        let first = [
            block.lanes[0].first().copied().unwrap_or(0.0),
            block.lanes[1].first().copied().unwrap_or(0.0),
        ];
        self.engage(echo_target, first);
        // ⛔ CRR-4: a stage in the path writes its buffers this block, so the
        // `engage` that next brings it back must empty them.
        if frames > 0 {
            self.echo_dirty |= self.echo_on;
            self.room_dirty |= self.room_on;
        }
        let mut room_peak = 0.0_f64;
        // ⛔ TASK-864: a character's device takes the block where Heat sits. ⚠
        // Taken out and put back, a pointer each way, so the strip's own stages
        // can run either side of it.
        if let Some(mut engine) = self.engine.take() {
            self.through_engine(engine.as_mut(), block, echo_target, &mut room_peak);
            self.engine = Some(engine);
        } else {
            let [left, right] = &mut block.lanes;
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let [out_l, out_r] = self.frame([*l, *r], echo_target, &mut room_peak);
                *l = out_l;
                *r = out_r;
            }
        }
        let [left, right] = &mut block.lanes;
        // ── Granular, then the compressor — Handscore's order (TASK-423) ──
        self.granular_block(left, right, seed);
        if self.compressor_on {
            self.compressor_block(left, right);
        }
        // ⛔ TASK-867: Tame, last. ⚠ Taken out and put back, as a character's
        // engine is.
        if let Some(mut engine) = self.tame.take() {
            self.tame_block(engine.as_mut(), block);
            self.tame = Some(engine);
        }
        self.disengage(echo_target, room_peak);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Context;

    const RATE: f64 = 48_000.0;
    const BLOCK: usize = 256;

    /// A strip with these knobs, arrived — as the rack builds a fresh one.
    fn strip(knobs: StripKnobs) -> StripFx {
        let mut strip = StripFx::new(RATE, BLOCK);
        for (index, value) in knobs.params().iter().enumerate() {
            strip.set_param(index, *value);
        }
        strip.settle();
        strip
    }

    /// Runs a stereo signal through, a block at a time, as the rack does. ⚠ Any
    /// device, so a character is run beside the device whose engine it is.
    fn run(strip: &mut dyn StockDevice, left: &[f64], right: &[f64]) -> (Vec<f64>, Vec<f64>) {
        run_in(strip, left, right, BLOCK)
    }

    /// [`run`], in blocks of `block` frames.
    fn run_in(
        strip: &mut dyn StockDevice,
        left: &[f64],
        right: &[f64],
        block: usize,
    ) -> (Vec<f64>, Vec<f64>) {
        let mut out_l = Vec::with_capacity(left.len());
        let mut out_r = Vec::with_capacity(right.len());
        for (l, r) in left.chunks(block).zip(right.chunks(block)) {
            let mut samples: Vec<f64> = l.iter().chain(r.iter()).copied().collect();
            let mut block = Block::split(&mut samples, Context::default());
            strip.process(&mut block);
            let frames = l.len();
            out_l.extend_from_slice(&samples[..frames]);
            out_r.extend_from_slice(&samples[frames..]);
        }
        (out_l, out_r)
    }

    fn sine(hz: f64, seconds: f64, level: f64) -> Vec<f64> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (RATE * seconds) as usize;
        (0..frames)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f64 / RATE;
                level * (core::f64::consts::TAU * hz * t).sin()
            })
            .collect()
    }

    /// A busy signal with no simple structure: a few sines and a ramp.
    fn music(seconds: f64) -> Vec<f64> {
        let a = sine(110.0, seconds, 0.3);
        let b = sine(1_370.0, seconds, 0.2);
        let c = sine(7_900.0, seconds, 0.1);
        a.iter()
            .zip(&b)
            .zip(&c)
            .enumerate()
            .map(|(i, ((a, b), c))| {
                #[allow(clippy::cast_precision_loss)]
                let ramp = (i % 977) as f64 / 977.0 - 0.5;
                a + b + c + 0.05 * ramp
            })
            .collect()
    }

    /// RMS in a band around `hz`, measured with this crate's own band-pass.
    fn energy_at(signal: &[f64], hz: f64) -> f64 {
        let mut band = Svf::new(Band::band_pass(hz, 8.0), RATE);
        #[allow(clippy::cast_precision_loss)]
        let count = signal.len() as f64;
        (signal.iter().map(|x| band.process(*x).powi(2)).sum::<f64>() / count).sqrt()
    }

    fn rms(signal: &[f64]) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let count = signal.len().max(1) as f64;
        (signal.iter().map(|x| x * x).sum::<f64>() / count).sqrt()
    }

    fn with(index: usize, value: f64) -> StripKnobs {
        let mut params = [0.0; KNOBS];
        params[index] = value;
        StripKnobs::from_params(params)
    }

    #[test]
    fn every_default_is_zero_and_zero_is_bypass() {
        assert_eq!(PARAMS.len(), KNOBS);
        // ⛔ Every effect knob (the seven and Granular) defaults to zero, and
        // the compressor defaults OFF — its settings at Handscore's starting
        // point, which change nothing while it is off (TASK-423).
        for spec in &PARAMS[..EFFECT_KNOBS] {
            assert!(
                spec.default == 0.0,
                "{} defaults to {}",
                spec.id,
                spec.default
            );
        }
        assert!(
            PARAMS[COMPRESSOR_ON].default == 0.0,
            "the compressor starts on"
        );
        assert!(StripKnobs::default().is_bypass());
        assert!(!with(ROOM, 0.001).is_bypass());
        assert!(!with(GRANULAR, 0.001).is_bypass());
        assert!(!with(COMPRESSOR_ON, 1.0).is_bypass());
        assert!(StripKnobs::from_params([-0.0; KNOBS]).is_bypass());
        // ⚠ The compressor's settings alone, with it off, are still bypass.
        let moved = StripKnobs {
            compressor_threshold_db: -40.0,
            compressor_makeup_db: 12.0,
            ..StripKnobs::default()
        };
        assert!(moved.is_bypass());
    }

    /// ⛔⛔ **THE SAME BITS.** Not close — identical, every sample.
    #[test]
    fn at_rest_the_strip_hands_back_exactly_what_it_was_given() {
        let input = music(1.0);
        let other: Vec<f64> = input.iter().map(|x| -0.7 * x).collect();
        let mut fx = strip(StripKnobs::default());
        let (l, r) = run(&mut fx, &input, &other);
        for (got, want) in l.iter().zip(&input).chain(r.iter().zip(&other)) {
            assert_eq!(got.to_bits(), want.to_bits());
        }
    }

    /// ⛔ **And after every knob has been turned up and back down**, once the
    /// tails have rung out, it is the input again — bit for bit.
    #[test]
    fn turned_back_to_zero_it_returns_to_exact_bypass() {
        let input = music(1.0);
        let mut fx = strip(StripKnobs {
            eq_low_db: 6.0,
            eq_mid_db: -6.0,
            eq_high_db: 3.0,
            room: 0.8,
            echo: 0.8,
            heat: 0.5,
            pitch_mod: 0.6,
            granular: 0.6,
            compressor_on: 1.0,
            ..StripKnobs::default()
        });
        let _ = run(&mut fx, &input, &input);
        for index in 0..KNOBS {
            fx.set_param(index, 0.0);
        }
        // ⚠ Long enough for the room (1.8 s to −60 dB) to fall below the floor.
        let silence = vec![0.0; (RATE * 8.0) as usize];
        let _ = run(&mut fx, &silence, &silence);
        assert!(fx.idle(), "a stage never left the path");
        let (l, r) = run(&mut fx, &input, &input);
        for (got, want) in l.iter().zip(&input).chain(r.iter().zip(&input)) {
            assert_eq!(got.to_bits(), want.to_bits());
        }
    }

    #[test]
    fn low_lifts_and_cuts_the_bottom() {
        let input = sine(40.0, 1.0, 0.25);
        let half = input.len() / 2;
        let before = rms(&input[half..]);
        let (up, _) = run(&mut strip(with(LOW, 12.0)), &input, &input);
        let (down, _) = run(&mut strip(with(LOW, -12.0)), &input, &input);
        assert!(rms(&up[half..]) > before * 2.5, "+12 dB did not lift 40 Hz");
        assert!(
            rms(&down[half..]) < before * 0.4,
            "-12 dB did not cut 40 Hz"
        );
        // ⚠ And it is a LOW shelf: 8 kHz barely moves.
        let top = sine(8_000.0, 0.5, 0.25);
        let (high, _) = run(&mut strip(with(LOW, 12.0)), &top, &top);
        let ratio = rms(&high[top.len() / 2..]) / rms(&top[top.len() / 2..]);
        assert!(
            (ratio - 1.0).abs() < 0.1,
            "the low shelf moved 8 kHz by {ratio}"
        );
    }

    #[test]
    fn mid_lifts_and_cuts_the_middle() {
        let input = sine(1_000.0, 1.0, 0.25);
        let half = input.len() / 2;
        let before = rms(&input[half..]);
        let (up, _) = run(&mut strip(with(MID, 12.0)), &input, &input);
        let (down, _) = run(&mut strip(with(MID, -12.0)), &input, &input);
        assert!(rms(&up[half..]) > before * 3.0);
        assert!(rms(&down[half..]) < before * 0.35);
    }

    #[test]
    fn high_lifts_and_cuts_the_top() {
        let input = sine(16_000.0, 1.0, 0.25);
        let half = input.len() / 2;
        let before = rms(&input[half..]);
        let (up, _) = run(&mut strip(with(HIGH, 12.0)), &input, &input);
        let (down, _) = run(&mut strip(with(HIGH, -12.0)), &input, &input);
        assert!(rms(&up[half..]) > before * 2.5);
        assert!(rms(&down[half..]) < before * 0.4);
        // ⚠ And it is a HIGH shelf: 80 Hz barely moves.
        let bass = sine(80.0, 1.0, 0.25);
        let (low, _) = run(&mut strip(with(HIGH, 12.0)), &bass, &bass);
        let ratio = rms(&low[bass.len() / 2..]) / rms(&bass[bass.len() / 2..]);
        assert!(
            (ratio - 1.0).abs() < 0.1,
            "the high shelf moved 80 Hz by {ratio}"
        );
    }

    /// A burst, then silence: what is heard in the silence is the effect.
    fn burst_then_silence(seconds: f64) -> Vec<f64> {
        let mut signal = sine(440.0, 0.25, 0.5);
        signal.resize((RATE * seconds) as usize, 0.0);
        signal
    }

    #[test]
    fn room_leaves_a_tail_and_more_room_leaves_more() {
        let input = burst_then_silence(1.5);
        let after = (RATE * 0.35) as usize;
        let dry_tail = rms(&input[after..]);
        assert!(dry_tail == 0.0);
        let (some, _) = run(&mut strip(with(ROOM, 0.3)), &input, &input);
        let (lots, _) = run(&mut strip(with(ROOM, 1.0)), &input, &input);
        let some_tail = rms(&some[after..]);
        let lots_tail = rms(&lots[after..]);
        assert!(some_tail > 1e-3, "no tail at 0.3: {some_tail}");
        assert!(
            lots_tail > some_tail * 2.0,
            "{lots_tail} against {some_tail}"
        );
    }

    #[test]
    fn echo_repeats_a_dotted_eighth_later_and_walks_across() {
        // An impulse on both sides at frame 0, at 120 BPM: the first repeat is
        // 375 ms later, on the LEFT; the second another 375 ms on, on the RIGHT.
        let mut input = vec![0.0; (RATE * 1.0) as usize];
        input[0] = 1.0;
        let (l, r) = run(&mut strip(with(ECHO, 1.0)), &input, &input);
        let at = (RATE * 0.375) as usize;
        let peak = |signal: &[f64], from: usize| -> f64 {
            signal[from - 4..from + 4]
                .iter()
                .fold(0.0_f64, |most, x| most.max(x.abs()))
        };
        assert!(
            peak(&l, at) > 0.1,
            "no first repeat on the left: {}",
            peak(&l, at)
        );
        assert!(
            peak(&r, at) < 1e-6,
            "the first repeat was not on the left alone"
        );
        assert!(peak(&r, 2 * at) > 0.02, "no second repeat on the right");
        // ⚠ And nothing in between: an echo, not a smear.
        assert!(peak(&l, at / 2) < 1e-9);
    }

    #[test]
    fn heat_adds_harmonics_and_more_heat_adds_more() {
        // ⚠ As a RATIO of the third harmonic to the fundamental, so the
        // measurement is about the shape and not about the level the drive's
        // gain happens to leave.
        let input = sine(220.0, 1.0, 0.5);
        let half = input.len() / 2;
        let third =
            |signal: &[f64]| energy_at(&signal[half..], 660.0) / energy_at(&signal[half..], 220.0);
        let clean = third(&input);
        let (warm, _) = run(&mut strip(with(HEAT, 0.3)), &input, &input);
        let (hot, _) = run(&mut strip(with(HEAT, 1.0)), &input, &input);
        assert!(third(&warm) > clean * 2.0, "no third harmonic at 0.3");
        assert!(third(&hot) > third(&warm), "more heat, not more harmonics");
    }

    #[test]
    fn pitch_mod_lifts_an_octave_and_opens_the_field() {
        let input = sine(220.0, 2.0, 0.4);
        let half = input.len() / 2;
        let octave_before = energy_at(&input[half..], 440.0);
        let (l, r) = run(&mut strip(with(PITCH_MOD, 1.0)), &input, &input);
        let octave_after = energy_at(&l[half..], 440.0);
        assert!(
            octave_after > octave_before * 3.0,
            "no lift: {octave_after} against {octave_before}"
        );
        let different = l[half..]
            .iter()
            .zip(&r[half..])
            .any(|(a, b)| (a - b).abs() > 1e-4);
        assert!(different, "a mono source stayed mono at full");
    }

    /// ⛔ **No knob jumps**: turning EQ Low from 0 to +18 between two blocks of
    /// a steady tone glides — consecutive samples never leap.
    #[test]
    fn a_knob_turned_mid_stream_glides_rather_than_clicks() {
        let input = sine(80.0, 0.5, 0.25);
        let mut fx = strip(StripKnobs::default());
        let (before, _) = run(&mut fx, &input[..BLOCK * 8], &input[..BLOCK * 8]);
        fx.set_param(LOW, 18.0);
        let (after, _) = run(&mut fx, &input[BLOCK * 8..], &input[BLOCK * 8..]);
        let joined: Vec<f64> = before.iter().chain(&after).copied().collect();
        let worst = joined
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0_f64, f64::max);
        // ⚠ An 80 Hz sine of 0.25 lifted by the shelf moves at most ~0.02 a
        // sample; switching the gain in one step would leap by about a whole
        // unit.
        assert!(worst < 0.1, "a sample leapt by {worst}");
    }

    /// ⛔⛔ **CRR-3 — ECHO TURNED DOWN RINGS OUT**, across the silent gaps
    /// between its repeats.
    ///
    /// ▶ An impulse into a full echo, and the knob turned to zero straight
    /// after. The send is shut, so nothing new goes in; what is in the lines
    /// must still come out — the module note's *"what is already ringing rings
    /// out"*. ⚠ It used to leave the path the first quiet block after the knob
    /// arrived at zero (~0.41 s): between the first repeat (375 ms, left) and
    /// the second (750 ms, right) the READ is digital silence, while the right
    /// line holds that second repeat — and the next `engage` emptied it.
    #[test]
    fn echo_turned_down_rings_out() {
        let mut input = vec![0.0; (RATE * 2.0) as usize];
        input[0] = 1.0;
        let mut fx = strip(with(ECHO, 1.0));
        let (mut l, mut r) = run(&mut fx, &input[..BLOCK], &input[..BLOCK]);
        fx.set_param(ECHO, 0.0);
        let (rest_l, rest_r) = run(&mut fx, &input[BLOCK..], &input[BLOCK..]);
        l.extend_from_slice(&rest_l);
        r.extend_from_slice(&rest_r);
        let at = (RATE * 0.375) as usize;
        let peak = |signal: &[f64], from: usize| -> f64 {
            signal[from - 4..from + 4]
                .iter()
                .fold(0.0_f64, |most, x| most.max(x.abs()))
        };
        assert!(
            peak(&l, at) > 0.1,
            "no first repeat on the left: {}",
            peak(&l, at)
        );
        assert!(
            peak(&r, 2 * at) > 0.02,
            "⛔ the second repeat was thrown away: {}",
            peak(&r, 2 * at)
        );
        assert!(
            peak(&l, 3 * at) > 0.005,
            "⛔ the third repeat was thrown away: {}",
            peak(&l, 3 * at)
        );
    }

    /// ⛔⛔ **CRR-4 / SR-2 — THE AUDIO THREAD EMPTIES A STAGE'S BUFFERS ONLY
    /// WHEN THEY HOLD SOMETHING.**
    ///
    /// ▶ `engage` emptied the echo lines and the room's tank every time a
    /// stage came into the path — megabytes of memset in the callback, at
    /// 192 kHz — including on a strip built a moment ago whose buffers had never
    /// been written; and `reset` emptied them as well, only for `engage` to do
    /// it again. ⚠ Counted, not timed: a wall clock on a shared machine proves
    /// nothing either way.
    #[test]
    fn a_stage_is_emptied_on_the_audio_thread_only_when_it_holds_something() {
        let input = music(0.1);
        let block = &input[..BLOCK];
        let mut both = with(ROOM, 1.0);
        both.echo = 1.0;
        let mut fx = strip(both);

        let _ = run(&mut fx, block, block);
        assert_eq!(
            fx.clears, 0,
            "a strip built a moment ago emptied buffers nothing had written"
        );

        fx.reset();
        assert_eq!(fx.clears, 0, "a reset emptied buffers on the audio thread");
        assert!(
            !fx.echo_on && !fx.room_on,
            "a reset left a stage in the path"
        );

        // ⚠ Both stages ran a block, so coming back each is emptied — once.
        let _ = run(&mut fx, block, block);
        assert_eq!(fx.clears, 2, "a stage that had run came back unemptied");
        let _ = run(&mut fx, block, block);
        assert_eq!(
            fx.clears, 2,
            "a stage already in the path was emptied again"
        );
    }

    /// ⛔⛔ **CRR-6 — HEAT BARELY UP IS A FADE, NOT A TREBLE CUT.**
    ///
    /// ▶ Below a tenth, Heat blends the dry signal with the shaper's, whose
    /// near-linear output is the input HALF A SAMPLE LATE (first-order
    /// anti-aliasing: `g·(x[n] + x[n−1])/2`). Blended with a dry side that is
    /// not late, the two cancel towards the top: at heat 0.05, 16 kHz comes out
    /// about 1.2 dB under what the two sides' own levels add up to. ⚠ The
    /// measure: a fade between two paths that are in step is the fade of their
    /// LEVELS — `(1 − b)·1 + b·g·cos(πf/fs)` — so that is what comes out.
    #[test]
    fn heat_barely_up_is_a_fade_and_not_a_treble_cut() {
        let hz = 16_000.0;
        let level = 10.0_f64.powf(-30.0 / 20.0);
        let input = sine(hz, 1.0, level);
        // ⚠ 24 000 frames: a whole number of the 3-sample period, so the
        // RMS of the steady state is exact.
        let half = input.len() / 2;
        let heat = 0.05;
        let (l, _) = run(&mut strip(with(HEAT, heat)), &input, &input);

        let blend = heat / HEAT_FADE_IN;
        let gain = heat.mul_add(9.0, 1.0) / (1.0 + heat);
        let rolled = (core::f64::consts::PI * hz / RATE).cos();
        let expected = (1.0 - blend) + blend * gain * rolled;
        let measured = rms(&l[half..]) / rms(&input[half..]);
        let off_db = 20.0 * (measured / expected).log10();
        assert!(
            off_db.abs() < 0.5,
            "⛔ heat {heat} at {hz} Hz came out {off_db:.2} dB off a fade of its two sides"
        );
    }

    /// ⛔ **Nothing it is fed makes it blow up**, at every knob's extreme, on
    /// every character of Heat's (TASK-864).
    #[test]
    fn nothing_at_any_extreme_makes_it_blow_up() {
        for character in Character::ALL {
            nothing_blows_up_on(character);
        }
    }

    fn nothing_blows_up_on(character: Character) {
        for knobs in [
            StripKnobs {
                eq_low_db: EQ_RANGE_DB,
                eq_mid_db: EQ_RANGE_DB,
                eq_high_db: EQ_RANGE_DB,
                room: 1.0,
                echo: 1.0,
                heat: 1.0,
                pitch_mod: 1.0,
                granular: 1.0,
                compressor_on: 1.0,
                compressor_threshold_db: -60.0,
                compressor_ratio: 20.0,
                compressor_attack_ms: 0.05,
                compressor_release_ms: 5.0,
                compressor_makeup_db: 24.0,
                heat_character: character.value(),
                compressor_source: Source::Fast.value(),
                tame: 1.0,
            },
            StripKnobs {
                eq_low_db: -EQ_RANGE_DB,
                eq_mid_db: -EQ_RANGE_DB,
                eq_high_db: -EQ_RANGE_DB,
                room: 1.0,
                echo: 1.0,
                heat: 1.0,
                pitch_mod: 1.0,
                granular: 1.0,
                compressor_on: 1.0,
                compressor_threshold_db: 0.0,
                compressor_ratio: 1.0,
                compressor_attack_ms: 300.0,
                compressor_release_ms: 3_000.0,
                compressor_makeup_db: -12.0,
                heat_character: character.value(),
                compressor_source: Source::SlowOptical.value(),
                tame: 1.0,
            },
        ] {
            let mut fx = strip(knobs);
            let hostile: Vec<f64> = (0..48_000)
                .map(|i| match i % 6 {
                    0 => f64::NAN,
                    1 => f64::INFINITY,
                    2 => 1.0e9,
                    3 => -1.0e9,
                    4 => 1.0e-310,
                    _ => 0.9,
                })
                .collect();
            let (l, r) = run(&mut fx, &hostile, &hostile);
            for sample in l.iter().chain(&r) {
                assert!(
                    sample.is_finite(),
                    "{character:?}: a non-finite sample came out"
                );
                assert!(sample.abs() < 1.0e4, "{character:?}: {sample} came out");
            }
            // ⚠ And what it rings out into is a clean silence — no
            // subnormals parked in a tail.
            let silence = vec![0.0; (RATE * 3.0) as usize];
            let (l, r) = run(&mut fx, &silence, &silence);
            for sample in l.iter().chain(&r) {
                assert!(sample.is_finite());
                assert!(
                    *sample == 0.0 || sample.abs() >= f64::MIN_POSITIVE,
                    "{character:?}: a subnormal came out: {sample:e}"
                );
            }
        }
    }

    #[test]
    fn a_control_out_of_range_or_not_a_number_is_clamped_at_the_door() {
        let mut fx = StripFx::new(RATE, BLOCK);
        fx.set_param(LOW, 99.0);
        assert!(fx.param(LOW) == EQ_RANGE_DB);
        fx.set_param(ROOM, -3.0);
        assert!(fx.param(ROOM) == 0.0);
        fx.set_param(HEAT, f64::NAN);
        assert!(fx.param(HEAT) == 0.0);
        // ⚠ An index it does not have is ignored, as every device does.
        fx.set_param(KNOBS + 3, 1.0);
        assert!(fx.param(KNOBS + 3) == 0.0);
    }

    // ── TASK-423: Granular and the strip compressor ─────────────────────

    /// ⛔ **Granular at 0 % is the dry sound, bit for bit** — Handscore's
    /// FR-089 — even turned up and back: once at 0 its stage writes nothing,
    /// so a strip whose Granular went up and came back is the strip that
    /// never had it. ⚠ 425.2: "at 0" is once the core's glide there has
    /// landed (to its last 1e-6, about 0.41 s on its 30 ms) — before that it
    /// fades, never cuts (`granular_turned_up_and_down_while_playing_never_clicks`);
    /// from then on, every sample is the reference's.
    #[test]
    fn granular_at_zero_is_the_dry_sound_bit_for_bit() {
        let input = music(2.0);
        let split = 4_800;
        // A strip whose Granular was up for its first 100 ms, then put back to 0 …
        let mut knobs = with(LOW, 6.0);
        knobs.granular = 0.8;
        let mut turned = strip(knobs);
        let _ = run(&mut turned, &input[..split], &input[..split]);
        turned.set_param(GRANULAR, 0.0);
        // … gliding out, a block at a time, until its stage leaves the path …
        let mut landed = split;
        while turned.granular_on {
            let end = landed + BLOCK;
            let _ = run(&mut turned, &input[landed..end], &input[landed..end]);
            landed = end;
            assert!(
                landed < split + 24_000,
                "Granular was still in the path half a second after it was turned to 0"
            );
        }
        let (got_l, got_r) = run(&mut turned, &input[landed..], &input[landed..]);
        assert!(got_l.len() > 48_000, "too little was compared");
        // … against one that never had it, in the same blocks: the EQ before
        // Granular heard the same.
        let mut reference = strip(with(LOW, 6.0));
        let _ = run(&mut reference, &input[..split], &input[..split]);
        let _ = run(&mut reference, &input[split..landed], &input[split..landed]);
        let (ref_l, ref_r) = run(&mut reference, &input[landed..], &input[landed..]);
        for (got, want) in got_l.iter().zip(&ref_l).chain(got_r.iter().zip(&ref_r)) {
            assert_eq!(
                got.to_bits(),
                want.to_bits(),
                "Granular at 0 moved a sample"
            );
        }
    }

    /// ⛔⛔ 425.2: **Granular turned up from 0 and back to 0 while the strip
    /// plays never clicks** — the strip's own rule, every knob glides (~30
    /// ms). ▶ It used to jump both ways: off, the core never ran, so turned
    /// up its first block started at the knob (`dry·(1 − a)`, the dry gone in
    /// one sample at full), and turned to 0 the stage left the path that very
    /// block, the wash cut to the dry in one sample (each a step of half full
    /// scale here). A 100 Hz sine at 0.5 moves at most 0.0065 a sample; each
    /// turn is made at its peak, and no sample in the 64 after it may step
    /// further than twice that.
    #[test]
    fn granular_turned_up_and_down_while_playing_never_clicks() {
        // 100 Hz: a period of 480 samples, its peaks at 120 + 480·k.
        let input = sine(100.0, 1.5, 0.5);
        let steepest = 0.5 * core::f64::consts::TAU * 100.0 / RATE;
        let (up, down) = (12_120, 36_120);
        let mut fx = strip(StripKnobs::default());
        let (mut out, _) = run(&mut fx, &input[..up], &input[..up]);
        fx.set_param(GRANULAR, 1.0);
        out.extend(run(&mut fx, &input[up..down], &input[up..down]).0);
        fx.set_param(GRANULAR, 0.0);
        out.extend(run(&mut fx, &input[down..], &input[down..]).0);
        let step = |n: usize| (out[n] - out[n - 1]).abs();
        for (name, at) in [("up", up), ("down", down)] {
            let worst = (at..at + 64).map(step).fold(0.0_f64, f64::max);
            assert!(
                worst <= 2.0 * steepest,
                "turned {name}, a sample stepped {worst:.4}; the sine itself never steps more than {steepest:.4}"
            );
        }
    }

    /// ⛔⛔ 425.2 follow-up (DR4): **Granular turned up on a running strip
    /// carries the part at once — the first time, and every time after — and
    /// plays exactly what `Wavelyne Granular Wash`'s core plays.** It reads the strip's
    /// recent past, as `Wavelyne Granular Wash` and Handscore's strip do. ▶ Its ring
    /// was written only while it was in the path — never at 0, and emptied as
    /// it came back — so turned up, its grains read seconds of silence: the
    /// dry faded over the glide and the wash had nothing to spread (50 to
    /// 550 ms after a 0.5 sine was turned to 1.0: 0.0116 RMS, 30 dB under the
    /// wash it settles at). ⚠ Not the settled level at once: that is the
    /// core's own build-up from rest, `Wavelyne Granular Wash`'s too — its first grain,
    /// spawned with the knob barely moved, sets the next a sixth of a second
    /// off, and its echo builds over seconds. So the floor is within 20 dB of
    /// the settled wash, and the exact proof is the core itself: one that
    /// heard the same audio at 0 and was turned the same way, sample for
    /// sample.
    #[test]
    fn granular_turned_up_on_a_running_strip_carries_the_part_at_once() {
        let input = sine(220.0, 12.0, 0.5);
        // Up at 2 s; down at 6 s; up again at 8 s, the strip at rest between
        // — every turn on a block's edge.
        let (up, down, again) = (96_000, 288_000, 384_000);
        let mut fx = strip(StripKnobs::default());
        let (mut out, _) = run(&mut fx, &input[..up], &input[..up]);
        fx.set_param(GRANULAR, 1.0);
        out.extend(run(&mut fx, &input[up..down], &input[up..down]).0);
        fx.set_param(GRANULAR, 0.0);
        out.extend(run(&mut fx, &input[down..again], &input[down..again]).0);
        assert!(fx.idle(), "Granular at 0 did not leave the path");
        fx.set_param(GRANULAR, 1.0);
        out.extend(run(&mut fx, &input[again..], &input[again..]).0);
        // ⚠ The wash's own level, settled: three to four seconds after the turn.
        let settled = rms(&out[up + 144_000..up + 192_000]);
        assert!(settled > 0.01, "the wash itself is silent: {settled}");
        // 50 ms to 550 ms after each turn.
        let heard = [up, again].map(|at| rms(&out[at + 2_400..at + 26_400]));
        assert!(
            heard.iter().all(|level| *level > 0.1 * settled),
            "turned up the first time and again, the strip played {:.4} and {:.4} where its wash settles at {settled:.4}",
            heard[0],
            heard[1]
        );
        // ⛔ And it is the core's own answer: a `Granular` seeded as the strip
        // seeds its own (the project's seed 0, salt 0), handed the same audio
        // in the same 256-frame pieces — at 0 while the strip's is out or
        // gliding out, at 1.0 while it is up.
        #[allow(clippy::cast_possible_truncation)]
        let mut core = Granular::new(RATE as f32, seed_for(0));
        let mut expected = Vec::with_capacity(input.len());
        for (index, piece) in input.chunks(BLOCK).enumerate() {
            let at = index * BLOCK;
            let amount = if (up..down).contains(&at) || at >= again {
                1.0
            } else {
                0.0
            };
            #[allow(clippy::cast_possible_truncation)]
            let narrowed: Vec<f32> = piece.iter().map(|x| *x as f32).collect();
            let (mut l, mut r) = (narrowed.clone(), narrowed);
            core.process(amount, &mut l, &mut r);
            expected.extend(l.iter().map(|x| f64::from(*x)));
        }
        for (name, range) in [("the first time", up..down), ("again", again..input.len())] {
            assert!(
                out[range.clone()]
                    .iter()
                    .zip(&expected[range])
                    .all(|(got, want)| got.to_bits() == want.to_bits()),
                "turned up {name}, the strip's Granular is not the core that listened"
            );
        }
    }

    /// ⛔⛔ 425.2 fix review (DR4'): **a reset of a strip whose Granular only
    /// listened empties nothing big on the audio thread** — CRR-4's promise,
    /// that Granular costs nothing on a strip that never turns it. ▶ Listening
    /// marked the core as holding something every block, so the block after any
    /// `reset` emptied its 4 s ring (about 1.5 MiB at 48 kHz, 6 MiB at
    /// 192 kHz) in the callback, Granular never turned. ⚠ What it heard before
    /// the reset is still forgotten: turned up later it plays, bit for bit,
    /// what a strip that heard only the audio since plays — the forgetting paid
    /// then, by a strip that turns it, for the part of the ring not heard again.
    #[test]
    fn a_reset_after_listening_alone_empties_nothing_big() {
        // Before the reset, more than the ring holds and loud — so a grain that
        // read any of it would be heard.
        let before = sine(330.0, 4.25, 0.9);
        let after = music(1.25);
        let heard = 48 * BLOCK;
        let mut fx = strip(StripKnobs::default());
        let _ = run(&mut fx, &before, &before);
        fx.reset();
        let _ = run(&mut fx, &after[..BLOCK], &after[..BLOCK]);
        assert_eq!(
            fx.granular.ring_clears(),
            0,
            "a reset of a strip whose Granular only listened emptied its ring on the audio thread"
        );
        let _ = run(&mut fx, &after[BLOCK..heard], &after[BLOCK..heard]);
        fx.set_param(GRANULAR, 1.0);
        let (got_l, got_r) = run(&mut fx, &after[heard..], &after[heard..]);
        // … against a strip that heard only what came after the reset.
        let mut fresh = strip(StripKnobs::default());
        let _ = run(&mut fresh, &after[..heard], &after[..heard]);
        fresh.set_param(GRANULAR, 1.0);
        let (want_l, want_r) = run(&mut fresh, &after[heard..], &after[heard..]);
        assert!(rms(&want_l) > 1e-3, "the wash itself is silent");
        assert!(
            got_l
                .iter()
                .zip(&want_l)
                .chain(got_r.iter().zip(&want_r))
                .all(|(got, want)| got.to_bits() == want.to_bits()),
            "turned up after a reset, Granular played something it heard before it"
        );
        assert!(
            fx.granular.ring_clears() <= 1,
            "the ring was emptied {} times",
            fx.granular.ring_clears()
        );
    }

    /// ⚠ DR4' as well: **a ring heard whole since the reset holds nothing from
    /// before it**, so turning Granular up then empties nothing at all — and
    /// plays what a strip that heard the same plays.
    #[test]
    fn a_reset_heard_over_costs_nothing_when_granular_turns() {
        let before = sine(330.0, 1.0, 0.9);
        let after = music(4.1);
        // Past the ring's 4 s, on a block's edge.
        let heard = 751 * BLOCK;
        let mut fx = strip(StripKnobs::default());
        let _ = run(&mut fx, &before, &before);
        fx.reset();
        let _ = run(&mut fx, &after[..heard], &after[..heard]);
        fx.set_param(GRANULAR, 1.0);
        let (got, _) = run(&mut fx, &after[heard..], &after[heard..]);
        assert_eq!(
            fx.granular.ring_clears(),
            0,
            "a ring heard whole again was emptied as Granular turned"
        );
        let mut fresh = strip(StripKnobs::default());
        let _ = run(&mut fresh, &after[..heard], &after[..heard]);
        fresh.set_param(GRANULAR, 1.0);
        let (want, _) = run(&mut fresh, &after[heard..], &after[heard..]);
        assert!(
            got.iter()
                .zip(&want)
                .all(|(got, want)| got.to_bits() == want.to_bits()),
            "turned up after a reset heard over, Granular is not the strip that heard the same"
        );
    }

    /// ⛔ **Turned up, it spreads a note over seconds with octave shimmer;
    /// rendered twice, the same bytes; on another strip, its own scatter.**
    #[test]
    fn granular_spreads_a_note_the_same_way_every_time() {
        let note = burst_then_silence(5.0);
        let render = |salt: u64| {
            let mut fx = StripFx::new(RATE, BLOCK);
            fx.granular_salt = salt;
            fx.set_param(GRANULAR, 1.0);
            fx.settle();
            run(&mut fx, &note, &note)
        };
        let (a_l, a_r) = render(3);
        let (b_l, b_r) = render(3);
        assert!(
            a_l.iter()
                .zip(&b_l)
                .chain(a_r.iter().zip(&b_r))
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "two renders of one project differed"
        );
        let (c_l, _) = render(4);
        assert!(
            a_l.iter()
                .zip(&c_l)
                .any(|(a, c)| a.to_bits() != c.to_bits()),
            "two strips scattered their grains the same way"
        );
        // Seconds after a quarter-second note, the wash still carries it.
        let late = &a_l[(RATE * 2.25) as usize..(RATE * 2.75) as usize];
        assert!(rms(late) > 1e-3, "nothing left of the note: {}", rms(late));
    }

    fn compressed(
        knobs: StripKnobs,
        left: &[f64],
        right: &[f64],
    ) -> (Vec<f64>, Vec<f64>, Option<f64>) {
        let mut fx = strip(knobs);
        let (l, r) = run(&mut fx, left, right);
        let reduction = fx.reduction_db();
        (l, r, reduction)
    }

    fn compressor(threshold: f64, ratio: f64) -> StripKnobs {
        StripKnobs {
            compressor_on: 1.0,
            compressor_threshold_db: threshold,
            compressor_ratio: ratio,
            compressor_attack_ms: 1.0,
            compressor_release_ms: 200.0,
            compressor_makeup_db: 0.0,
            ..StripKnobs::default()
        }
    }

    /// ⛔ **The compressor's static curve, and the light says what it took** —
    /// Handscore's own cases (its FR-104 tests), on `Wavelyne Compressor`'s gain
    /// computer: well over the knee a steady tone's level moves a ratio-th of
    /// what its input moves, and the reduction read back is the reduction heard.
    #[test]
    fn the_compressor_holds_its_static_curve_and_reports_its_reduction() {
        let level = |peak_db: f64| {
            let amplitude = crate::level::from_db(peak_db);
            let tone = sine(1_000.0, 1.0, amplitude);
            let (l, _, reduction) = compressed(compressor(-30.0, 4.0), &tone, &tone);
            let half = l.len() / 2;
            (
                crate::level::to_db(rms(&l[half..]) / rms(&tone[half..])),
                reduction,
            )
        };
        let (quiet, _) = level(-12.0);
        let (loud, reported) = level(-2.0);
        let measured_ratio = 10.0 / (10.0 + loud - quiet);
        assert!(
            (measured_ratio - 4.0).abs() < 0.3,
            "4:1 measured {measured_ratio:.2}:1 ({quiet:.2} and {loud:.2} dB)"
        );
        let reported = reported.expect("on, it reports a reduction");
        assert!(loud < -10.0, "it barely compressed: {loud:.2} dB");
        assert!(
            (loud - reported).abs() < 1.5,
            "the light says {reported:.2} dB and the audio moved {loud:.2} dB"
        );
        // A tone under the threshold is untouched, and the light dark.
        let (under, dark) = level(-45.0);
        assert!(
            under.abs() < 0.01,
            "under the threshold it moved {under:.3} dB"
        );
        assert!(dark.is_some_and(|db| db > -0.01));
    }

    /// ⛔ **Off, it is out of the path; on, the pair is one detector** — a loud
    /// left side turns a quiet right side down by the same gain.
    #[test]
    fn the_compressor_is_out_of_the_path_off_and_linked_on() {
        let input = music(0.5);
        let mut off = compressor(-40.0, 10.0);
        off.compressor_on = 0.0;
        off.compressor_makeup_db = 12.0;
        let (l, _, reduction) = compressed(off, &input, &input);
        assert!(l
            .iter()
            .zip(&input)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(reduction, None, "off, there is no reduction to light");
        let loud = sine(500.0, 0.5, 0.5);
        let quiet = sine(500.0, 0.5, 0.01);
        let (l, r, _) = compressed(compressor(-30.0, 8.0), &loud, &quiet);
        let half = l.len() / 2;
        let left = crate::level::to_db(rms(&l[half..]) / rms(&loud[half..]));
        let right = crate::level::to_db(rms(&r[half..]) / rms(&quiet[half..]));
        assert!(
            left < -6.0 && (left - right).abs() < 0.1,
            "left {left:.2} dB, right {right:.2} dB"
        );
    }

    /// A 100 Hz sine at 0.5 — a period of 480 samples, its peaks at
    /// 120 + 480·k — and the most it ever steps in one sample.
    fn hundred_hertz() -> (Vec<f64>, f64) {
        (
            sine(100.0, 1.5, 0.5),
            0.5 * core::f64::consts::TAU * 100.0 / RATE,
        )
    }

    /// The largest step from one sample to the next, from `from` on.
    fn largest_step_from(out: &[f64], from: usize) -> f64 {
        (from.max(1)..out.len())
            .map(|n| (out[n] - out[n - 1]).abs())
            .fold(0.0_f64, f64::max)
    }

    /// ⛔⛔ 425.2 follow-up (DR6): **the strip compressor switched off while it
    /// is reducing never clicks** — the strip's own rule, every control over
    /// its ~30 ms. ▶ Its gain went back to unity in one sample (here from
    /// about −15 dB: most of the sine's height in one step, at its peak). The
    /// switch is made at a peak, and no sample after it steps further than the
    /// sine's own steepest step. ⚠ Off and settled, it is out of the path
    /// again, the same bits.
    #[test]
    fn the_compressor_switched_off_while_reducing_never_clicks() {
        let (input, steepest) = hundred_hertz();
        let off = 24_120;
        let mut fx = strip(compressor(-30.0, 8.0));
        let (mut out, _) = run(&mut fx, &input[..off], &input[..off]);
        let reducing = fx.reduction_db().unwrap_or(0.0);
        assert!(reducing < -10.0, "it was not reducing: {reducing:.2} dB");
        fx.set_param(COMPRESSOR_ON, 0.0);
        out.extend(run(&mut fx, &input[off..], &input[off..]).0);
        let worst = largest_step_from(&out, off);
        assert!(
            worst <= steepest,
            "switched off, a sample stepped {worst:.4}; the sine itself never steps more than {steepest:.4}"
        );
        // … and once its fade has landed, it is out of the path, bit for bit.
        assert_eq!(fx.reduction_db(), None, "off and settled, it still reads");
        let tail = 48_000..out.len();
        assert!(
            out[tail.clone()]
                .iter()
                .zip(&input[tail])
                .all(|(got, want)| got.to_bits() == want.to_bits()),
            "off and settled, it moved a sample"
        );
    }

    /// ⛔⛔ 425.2 follow-up (DR6): **and switched on, it fades in** — the
    /// same rule. ▶ Its makeup arrived in one sample: +6 dB on a sine under
    /// its threshold doubled it between two samples, at its peak. No sample
    /// after the switch steps further than the settled output's own steepest
    /// step — twice the sine's.
    #[test]
    fn the_compressor_switched_on_while_playing_never_clicks() {
        let (input, steepest) = hundred_hertz();
        let on = 12_120;
        let mut knobs = compressor(0.0, 4.0);
        knobs.compressor_on = 0.0;
        knobs.compressor_makeup_db = 6.0;
        let mut fx = strip(knobs);
        let (mut out, _) = run(&mut fx, &input[..on], &input[..on]);
        fx.set_param(COMPRESSOR_ON, 1.0);
        out.extend(run(&mut fx, &input[on..], &input[on..]).0);
        let makeup = crate::level::from_db(6.0);
        let worst = largest_step_from(&out, on);
        assert!(
            worst <= makeup * steepest,
            "switched on, a sample stepped {worst:.4}; the settled output never steps more than {:.4}",
            makeup * steepest
        );
    }

    // ── TASK-864: Heat's characters ─────────────────────────────────────

    /// A strip on `character` with Heat at `heat` and nothing else touched,
    /// arrived.
    fn heated(character: Character, heat: f64) -> StripFx {
        strip(StripKnobs {
            heat,
            heat_character: character.value(),
            ..StripKnobs::default()
        })
    }

    /// The inline stage's arithmetic, written out: `curve` on the shared
    /// shaper, run `scale` under its ceiling, at a Heat past its first tenth.
    fn inline_heat(input: &[f64], heat: f64, curve: Curve, scale: f64) -> Vec<f64> {
        let drive = heat.mul_add(9.0, 1.0);
        let mut shaper = Shaper::new(curve);
        shaper.prime(drive * scale * input[0]);
        input
            .iter()
            .map(|x| {
                let hot = shaper.process(drive * scale * x) / scale / (1.0 + heat);
                1.0_f64.mul_add(hot - x, *x)
            })
            .collect()
    }

    /// ⛔⛔ **THE DEFAULT IS THE HEAT IT ALWAYS WAS, TO THE BIT** — so every
    /// project written before the characters sounds as it did. Held three
    /// ways: against the fourteen knobs such a project hands the strip, against
    /// the stage's arithmetic written out, and by the latency staying none.
    #[test]
    fn the_default_character_is_the_heat_it_always_was() {
        let input = music(0.5);
        let heat = 0.6;
        // ⚠ The knobs a project written before TASK-864 has: fourteen.
        let mut old = StripFx::new(RATE, BLOCK);
        for (index, value) in with(HEAT, heat).params()[..HEAT_CHARACTER]
            .iter()
            .enumerate()
        {
            old.set_param(index, *value);
        }
        old.settle();
        let (before, _) = run(&mut old, &input, &input);
        let mut fx = heated(Character::Heat, heat);
        let (after, _) = run(&mut fx, &input, &input);
        let written = inline_heat(&input, heat, Curve::Tanh, 1.0);
        for ((before, after), written) in before.iter().zip(&after).zip(&written) {
            assert_eq!(before.to_bits(), after.to_bits());
            assert_eq!(after.to_bits(), written.to_bits());
        }
        assert_eq!(PARAMS[HEAT_CHARACTER].default, Character::Heat.value());
        assert_eq!(fx.latency_samples(), 0);
        assert!(fx.engine.is_none());
    }

    /// ⛔ **Soft is the shared shaper's cubic knee under Heat's own law**: the
    /// same stage, the same drive, the same top, a different knee — and no
    /// latency, since it runs inline.
    #[test]
    fn soft_is_the_shared_shapers_cubic_under_heats_own_law() {
        let input = music(0.5);
        let heat = 0.6;
        let mut fx = heated(Character::Soft, heat);
        let (out, _) = run(&mut fx, &input, &input);
        let written = inline_heat(&input, heat, Curve::Cubic, SOFT_CEILING);
        for (got, want) in out.iter().zip(&written) {
            assert_eq!(got.to_bits(), want.to_bits());
        }
        assert_eq!(fx.latency_samples(), 0);
        assert!(fx.engine.is_none(), "Soft built a device");

        // ⛔ A quiet note leaves at Heat's gain, and a loud one never passes
        // Heat's top: Soft differs from Heat by its knee alone.
        let gain = heat.mul_add(9.0, 1.0) / (1.0 + heat);
        let quiet = sine(220.0, 0.5, 1.0e-4);
        let (soft, _) = run(&mut heated(Character::Soft, heat), &quiet, &quiet);
        let measured = rms(&soft[4_800..]) / rms(&quiet[4_800..]);
        assert!(
            (measured / gain - 1.0).abs() < 1.0e-3,
            "⛔ Soft's small-signal gain is {measured}, Heat's is {gain}"
        );
        let loud = sine(220.0, 0.5, 4.0);
        let (soft, _) = run(&mut heated(Character::Soft, heat), &loud, &loud);
        let top = soft.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
        assert!(
            top <= 1.0 / (1.0 + heat) + 1.0e-9 && top > 0.99 / (1.0 + heat),
            "⛔ Soft tops out at {top}, Heat's top is {}",
            1.0 / (1.0 + heat)
        );
        // ⚠ And it is not Heat: the knee is another shape.
        let (hot, _) = run(&mut heated(Character::Heat, heat), &input, &input);
        assert!(out.iter().zip(&hot).any(|(soft, hot)| soft != hot));
    }

    /// ⛔⛔ **TAPE, TUBE AND CLIP ARE THEIR DEVICES' OWN ENGINES** — never a
    /// second: the strip's output is the device's, at the same drive, to the
    /// bit, and the strip is as late as the device says.
    #[test]
    fn tape_tube_and_clip_are_their_devices_engines_at_the_same_drive() {
        let input = music(0.5);
        let other: Vec<f64> = input.iter().map(|x| -0.7 * x).collect();
        for character in [Character::Tape, Character::Tube, Character::Clip] {
            for heat in [0.05, 0.6, 1.0] {
                let mut fx = heated(character, heat);
                let (l, r) = run(&mut fx, &input, &other);
                // ⚠ The device as the strip builds it and runs it: at Heat
                // zero, then told where Heat is, then arrived, and
                // `ENGINE_CHUNK` frames at a time.
                let type_id = character.device().expect("it runs a device");
                let rest = character.voicing(0.0).expect("it is voiced");
                let mut device =
                    crate::registry::build_with(type_id, &rest, RATE, BLOCK).expect("built");
                for (index, value) in character.voicing(heat).expect("it is voiced") {
                    device.set_param(index, value);
                }
                device.settle();
                let (want_l, want_r) = run_in(device.as_mut(), &input, &other, ENGINE_CHUNK);
                for (got, want) in l.iter().zip(&want_l).chain(r.iter().zip(&want_r)) {
                    assert_eq!(
                        got.to_bits(),
                        want.to_bits(),
                        "⛔ {character:?} at Heat {heat} is not {type_id}"
                    );
                }
                assert_eq!(fx.latency_samples(), device.latency_samples());
                assert!(
                    fx.latency_samples() > 0,
                    "⛔ {character:?} runs oversampled, and declares no latency"
                );
                // ⚠ And it does something: this is not the dry sound.
                let late = fx.latency_samples() as usize;
                let moved = l[late..]
                    .iter()
                    .zip(&input)
                    .any(|(out, dry)| (out - dry).abs() > 1.0e-4);
                assert!(moved, "⛔ {character:?} at Heat {heat} changed nothing");
            }
        }
    }

    /// ⛔ **The device it builds is the device's defaults under the voicing**:
    /// the one a producer drops on a chain and turns the same way.
    #[test]
    fn a_character_is_its_device_at_its_defaults_under_the_voicing() {
        let input = music(0.5);
        for character in [Character::Tape, Character::Tube, Character::Clip] {
            let heat = 0.6;
            let mut fx = heated(character, heat);
            let (out, _) = run(&mut fx, &input, &input);
            let type_id = character.device().expect("it runs a device");
            let voicing = character.voicing(heat).expect("it is voiced");
            let mut device =
                crate::registry::build_with(type_id, &voicing, RATE, BLOCK).expect("built");
            let (want, _) = run_in(device.as_mut(), &input, &input, ENGINE_CHUNK);
            let worst = out
                .iter()
                .zip(&want)
                .fold(0.0_f64, |worst, (got, want)| worst.max((got - want).abs()));
            assert!(
                worst < 1.0e-9,
                "⛔ {character:?} is {worst:e} away from {type_id} set the same way"
            );
        }
    }

    /// ⛔ **With Heat at zero, a character's engine passes the dry sound to
    /// the bit, late by its latency** — the strip stays as late as it told the
    /// graph it is, whatever the knob does.
    #[test]
    fn heat_at_zero_on_an_engine_is_the_dry_sound_as_late_as_the_engine() {
        let input = music(0.5);
        let other: Vec<f64> = input.iter().map(|x| -0.7 * x).collect();
        for character in [Character::Tape, Character::Tube, Character::Clip] {
            let mut fx = heated(character, 0.0);
            let late = fx.latency_samples() as usize;
            assert!(late > 0);
            let (l, r) = run(&mut fx, &input, &other);
            for (got, dry) in l[late..]
                .iter()
                .zip(&input)
                .chain(r[late..].iter().zip(&other))
            {
                assert_eq!(
                    got.to_bits(),
                    dry.to_bits(),
                    "⛔ {character:?} at Heat zero is not the dry sound, {late} late"
                );
            }
            assert!(l[..late].iter().all(|sample| *sample == 0.0));
        }
    }

    /// ⛔ **Heat turned on an engine glides**: the device moves its own
    /// controls, so a knob dragged up is never a step.
    #[test]
    fn heat_turned_on_an_engine_never_clicks() {
        let input = sine(100.0, 1.0, 0.25);
        for character in [Character::Tape, Character::Tube, Character::Clip] {
            let mut fx = heated(character, 0.0);
            let (settled, _) = run(&mut fx, &input, &input);
            fx.set_param(HEAT, 1.0);
            let (turned, _) = run(&mut fx, &input, &input);
            // ⚠ A 100 Hz sine at a quarter scale moves at most 0.0033 a sample;
            // a step would be many times that.
            let all: Vec<f64> = settled.iter().chain(&turned).copied().collect();
            let largest = all.windows(2).skip(4_800).fold(0.0_f64, |largest, pair| {
                largest.max((pair[1] - pair[0]).abs())
            });
            assert!(
                largest < 0.05,
                "⛔ {character:?}: Heat turned up stepped {largest} in one sample"
            );
        }
    }

    /// ⛔ **The character is never moved on the audio thread**: it builds or
    /// lets go a device, so the graph builds the strip fresh (the rack reads
    /// this answer). Every other control still moves live — but Tame's first
    /// move off zero (TASK-867), which builds its engine
    /// (`only_tames_first_move_off_zero_is_made_off_the_audio_thread`).
    #[test]
    fn the_character_is_chosen_off_the_audio_thread_and_nothing_else_is() {
        let fx = StripFx::new(RATE, BLOCK);
        for (index, spec) in PARAMS.iter().enumerate() {
            assert_eq!(
                fx.param_is_realtime(index),
                index != HEAT_CHARACTER && index != TAME,
                "{}",
                spec.id
            );
        }
    }

    /// ⛔ **An engine's memory is held only by a strip that chose it**
    /// (TASK-679D's rule), and a character chosen again builds nothing.
    #[test]
    fn only_a_strip_on_tape_tube_or_clip_holds_an_engine() {
        for character in Character::ALL {
            let fx = heated(character, 0.5);
            assert_eq!(
                fx.engine.is_some(),
                character.device().is_some(),
                "{character:?}"
            );
            assert_eq!(fx.param(HEAT_CHARACTER), character.value());
        }
        // ⚠ Back to Heat lets the device go.
        let mut fx = heated(Character::Tape, 0.5);
        fx.set_param(HEAT_CHARACTER, Character::Heat.value());
        assert!(fx.engine.is_none());
        assert_eq!(fx.latency_samples(), 0);
        // ⚠ And a new rate builds the engine again, at that rate.
        let mut fx = heated(Character::Clip, 0.5);
        fx.prepare(96_000.0, BLOCK);
        assert!(fx.engine.is_some());
        assert_eq!(fx.param(HEAT_CHARACTER), Character::Clip.value());
    }

    /// ⛔ A value from a file or a lane names a character that is there.
    #[test]
    fn a_character_out_of_range_is_held_to_the_list() {
        assert_eq!(Character::at(-3.0), Character::Heat);
        assert_eq!(Character::at(f64::NAN), Character::Heat);
        assert_eq!(Character::at(1.4), Character::Tape);
        assert_eq!(Character::at(2.5), Character::Soft);
        assert_eq!(Character::at(99.0), Character::Clip);
        for (index, character) in Character::ALL.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let value = index as f64;
            assert_eq!(Character::at(value), *character);
            assert_eq!(character.value(), value);
        }
        assert_eq!(PARAMS[HEAT_CHARACTER].choices.len(), Character::ALL.len());
        // ⚠ Every device a character names is on the roster, built.
        for character in Character::ALL {
            if let Some(type_id) = character.device() {
                assert!(
                    crate::registry::build(type_id, RATE, BLOCK).is_some(),
                    "{character:?} names {type_id}, which is not built"
                );
            }
        }
    }

    // ── TASK-867: the compressor's sources, and Tame ────────────────────

    /// The strip compressor written out, with a source's numbers: one
    /// detector across the pair, each side high-passed first, the knee's gain
    /// computer, the makeup after. ⚠ Settled knobs: nothing glides.
    fn written_out_compressor(
        voicing: CompressorVoicing,
        knobs: &StripKnobs,
        left: &[f64],
        right: &[f64],
    ) -> (Vec<f64>, Vec<f64>) {
        let band = Band::high_pass(voicing.sidechain_hz, core::f64::consts::FRAC_1_SQRT_2);
        let mut high_pass = [Svf::new(band, RATE); 2];
        let mut follower = Follower::new(
            voicing.detection,
            knobs.compressor_attack_ms / 1_000.0 * voicing.attack,
            knobs.compressor_release_ms / 1_000.0 * voicing.release,
            RATE,
        );
        let threshold = knobs.compressor_threshold_db + voicing.threshold_offset_db;
        let ratio = (knobs.compressor_ratio - 1.0).mul_add(voicing.ratio, 1.0);
        left.iter()
            .zip(right)
            .map(|(l, r)| {
                let sensed = high_pass[0]
                    .process(*l)
                    .abs()
                    .max(high_pass[1].process(*r).abs());
                let level_db = crate::level::to_db(follower.process(sensed));
                let total =
                    crate::devices::gain_reduction_db(level_db, threshold, ratio, voicing.knee_db)
                        + knobs.compressor_makeup_db;
                let gain = if total == 0.0 {
                    1.0
                } else {
                    crate::level::from_db(total)
                };
                (l * gain, r * gain)
            })
            .unzip()
    }

    fn same_bits(got: (&[f64], &[f64]), want: (&[f64], &[f64])) -> bool {
        got.0.len() == want.0.len()
            && got
                .0
                .iter()
                .zip(want.0)
                .chain(got.1.iter().zip(want.1))
                .all(|(got, want)| got.to_bits() == want.to_bits())
    }

    /// ⛔⛔ **GENERAL IS THE STRIP COMPRESSOR AS IT ALWAYS WAS, TO THE BIT** —
    /// the roadmap's *General nulls against an old project*. A list written
    /// before the sources (fifteen controls, no source, no Tame) and one that
    /// names General both render the compressor written out with the numbers
    /// it has always had — spelled here, never read from the engine's own.
    #[test]
    fn general_is_the_compressor_it_always_was_to_the_bit() {
        let input = music(1.0);
        let other: Vec<f64> = input.iter().map(|x| -0.7 * x).collect();
        let mut knobs = compressor(-30.0, 4.0);
        knobs.compressor_makeup_db = 3.0;
        let always = CompressorVoicing {
            detection: Detection::Hybrid,
            attack: 1.0,
            release: 1.0,
            knee_db: 6.0,
            ratio: 1.0,
            sidechain_hz: 20.0,
            threshold_offset_db: 0.0,
        };
        assert_eq!(Source::General.voicing(), always);
        let (want_l, want_r) = written_out_compressor(always, &knobs, &input, &other);
        // A project from before: the fifteen controls it knew.
        let mut old = StripFx::new(RATE, BLOCK);
        for (index, value) in knobs.params()[..15].iter().enumerate() {
            old.set_param(index, *value);
        }
        old.settle();
        let (l, r) = run(&mut old, &input, &other);
        assert!(
            same_bits((&l, &r), (&want_l, &want_r)),
            "⛔ an old project's strip compressor moved a sample"
        );
        assert!(old.tame.is_none());
        assert_eq!(old.latency_samples(), 0);
        // And General, named.
        knobs.compressor_source = Source::General.value();
        let (l, r, _) = compressed(knobs, &input, &other);
        assert!(
            same_bits((&l, &r), (&want_l, &want_r)),
            "⛔ General is not the compressor it always was"
        );
        // ⚠ It compressed: this is not a comparison of two dry sounds.
        assert!(rms(&l) < 0.8 * rms(&input));
    }

    /// ⛔ **Each source's settings reach the engine**: the strip on a source is
    /// the compressor written out with that source's numbers, to the bit; no
    /// two sources have the same numbers; and none sounds as General does.
    #[test]
    fn each_source_reaches_the_compressor_with_its_own_numbers() {
        let input = music(1.0);
        let other: Vec<f64> = input.iter().map(|x| -0.7 * x).collect();
        let knobs = compressor(-30.0, 4.0);
        let (general_l, ..) = compressed(knobs, &input, &other);
        let mut seen = vec![Source::General.voicing()];
        for source in Source::ALL.into_iter().skip(1) {
            let voicing = source.voicing();
            assert!(
                !seen.contains(&voicing),
                "⛔ {source:?} has another source's numbers"
            );
            seen.push(voicing);
            let mut sourced = knobs;
            sourced.compressor_source = source.value();
            let (l, r, reduction) = compressed(sourced, &input, &other);
            let (want_l, want_r) = written_out_compressor(voicing, &sourced, &input, &other);
            assert!(
                same_bits((&l, &r), (&want_l, &want_r)),
                "⛔ {source:?}'s numbers did not reach the compressor"
            );
            assert!(
                l.iter().zip(&general_l).any(|(a, b)| a != b),
                "⛔ {source:?} sounds as General does"
            );
            assert!(reduction.is_some_and(|db| db < -1.0), "{source:?}");
        }
    }

    /// ⛔ **What each source is for, measured.** Drums catches a hit sooner
    /// than General and Bass lets the pluck through; Vocal's detector does not
    /// hear the rumble under a voice; and Bass holds a steady note more firmly
    /// than the knob reads, Vocal more gently.
    #[test]
    fn the_sources_move_as_their_styles_do() {
        let sourced = |source: Source, attack_ms: f64| {
            let mut knobs = compressor(-30.0, 4.0);
            knobs.compressor_attack_ms = attack_ms;
            knobs.compressor_source = source.value();
            knobs
        };
        let peak = |signal: &[f64]| signal.iter().fold(0.0_f64, |most, x| most.max(x.abs()));
        // The gain 5 ms into a tone, over one of its periods.
        let onset = |source: Source| {
            let tone = sine(1_000.0, 0.5, 0.5);
            let (l, ..) = compressed(sourced(source, 20.0), &tone, &tone);
            crate::level::to_db(peak(&l[240..288]) / peak(&tone[240..288]))
        };
        let (drums, general, bass) = (
            onset(Source::Fast),
            onset(Source::General),
            onset(Source::SlowOptical),
        );
        assert!(
            drums < general - 1.0,
            "Drums took {drums:.2} dB at 5 ms, General {general:.2}"
        );
        assert!(
            bass > general + 1.0,
            "Bass took {bass:.2} dB at 5 ms, General {general:.2}"
        );
        // The gain on a steady tone, settled.
        let steady = |source: Source, hz: f64| {
            let tone = sine(hz, 1.5, 0.5);
            let (l, ..) = compressed(sourced(source, 1.0), &tone, &tone);
            let half = l.len() / 2;
            crate::level::to_db(rms(&l[half..]) / rms(&tone[half..]))
        };
        let (vocal, general) = (
            steady(Source::Levelling, 40.0),
            steady(Source::General, 40.0),
        );
        assert!(
            vocal > general + 6.0,
            "a 40 Hz rumble took {vocal:.2} dB off a voice, {general:.2} off General"
        );
        let (bass, general, vocal) = (
            steady(Source::SlowOptical, 1_000.0),
            steady(Source::General, 1_000.0),
            steady(Source::Levelling, 1_000.0),
        );
        assert!(
            bass < general - 0.5 && vocal > general + 0.5,
            "at 4:1 Bass took {bass:.2} dB, General {general:.2}, Vocal {vocal:.2}"
        );
    }

    /// ⛔ **A source chosen while the compressor is reducing never clicks**:
    /// its knee, its threshold and its ratio glide to the new source, and its
    /// detector changes behind its own attack and release. The choice is made
    /// at the sine's peak, and no sample after it steps further than the
    /// sine's own steepest step.
    #[test]
    fn a_source_chosen_while_reducing_never_clicks() {
        let (input, steepest) = hundred_hertz();
        let at = 24_120;
        for source in Source::ALL.into_iter().skip(1) {
            let mut fx = strip(compressor(-30.0, 8.0));
            let (mut out, _) = run(&mut fx, &input[..at], &input[..at]);
            let reducing = fx.reduction_db().unwrap_or(0.0);
            assert!(reducing < -10.0, "it was not reducing: {reducing:.2} dB");
            fx.set_param(COMPRESSOR_SOURCE, source.value());
            out.extend(run(&mut fx, &input[at..], &input[at..]).0);
            let worst = largest_step_from(&out, at);
            assert!(
                worst <= steepest,
                "⛔ {source:?} chosen: a sample stepped {worst:.4}; the sine never steps more than {steepest:.4}"
            );
            assert_eq!(fx.compressor_source, source);
        }
    }

    /// ⛔ A value from a file or a lane names a source that is there.
    /// ⛔⛔ Named by how the compressor behaves, never by an instrument (Landr US 9,304,988 B2
    /// claim 3; the owner's choice of 2026-12-05 night, `docs/legal/decisions-2026-12-05.md` § 14).
    #[test]
    fn the_compressor_styles_name_no_instrument() {
        let spec = &PARAMS[COMPRESSOR_SOURCE];
        assert_eq!(spec.name, "Style");
        for choice in spec.choices {
            let lower = choice.to_lowercase();
            for word in [
                "vocal", "voice", "guitar", "bass", "synth", "drum", "piano", "keys",
            ] {
                assert!(!lower.contains(word), "{choice} names an instrument");
            }
        }
        assert_eq!(spec.choices.len(), Source::ALL.len());
    }

    #[test]
    fn a_source_out_of_range_is_held_to_the_list() {
        assert_eq!(Source::at(-3.0), Source::General);
        assert_eq!(Source::at(f64::NAN), Source::General);
        assert_eq!(Source::at(1.4), Source::Levelling);
        assert_eq!(Source::at(99.0), Source::Fast);
        for (index, source) in Source::ALL.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let value = index as f64;
            assert_eq!(Source::at(value), *source);
            assert_eq!(source.value(), value);
        }
        assert_eq!(PARAMS[COMPRESSOR_SOURCE].choices.len(), Source::ALL.len());
        assert_eq!(PARAMS.len(), KNOBS);
    }

    /// A strip with Tame at `tame` and nothing else touched, arrived.
    fn tamed(tame: f64) -> StripFx {
        strip(StripKnobs {
            tame,
            ..StripKnobs::default()
        })
    }

    /// Music with a resonance ringing over it: a loud narrow tone at 3.1 kHz.
    fn ringing(seconds: f64) -> Vec<f64> {
        music(seconds)
            .iter()
            .zip(sine(3_100.0, seconds, 0.4))
            .map(|(music, ring)| music + ring)
            .collect()
    }

    /// `Wavelyne Resonance` as the strip builds it and runs it: at rest, then
    /// told where Tame is, then arrived, `ENGINE_CHUNK` frames at a time.
    fn resonance_at(tame: f64) -> Box<dyn StockDevice> {
        use crate::devices::strip_voicing;
        let mut device =
            crate::registry::build_with(TAME_DEVICE, &strip_voicing::tame(0.0), RATE, BLOCK)
                .expect("built");
        for (index, value) in strip_voicing::tame(tame) {
            device.set_param(index, value);
        }
        device.settle();
        device
    }

    /// ⛔⛔ **TAME IS WAVELYNE RESONANCE'S OWN ENGINE** — never a second: past
    /// the knob's first notch the strip's output is that device's at the same
    /// settings, to the bit (the roadmap asks for −90 dB), and the strip is as
    /// late as the device says. And it tames: a resonance ringing over the
    /// music comes out lower.
    #[test]
    fn tame_is_wavelyne_resonances_own_engine_at_the_same_settings() {
        let input = ringing(1.0);
        let other: Vec<f64> = input.iter().map(|x| -0.7 * x).collect();
        for tame in [0.05, 0.5, 1.0] {
            let mut fx = tamed(tame);
            let (l, r) = run(&mut fx, &input, &other);
            let mut device = resonance_at(tame);
            let (want_l, want_r) = run_in(device.as_mut(), &input, &other, ENGINE_CHUNK);
            assert!(
                same_bits((&l, &r), (&want_l, &want_r)),
                "⛔ Tame at {tame} is not Wavelyne Resonance at the same settings"
            );
            assert_eq!(fx.latency_samples(), device.latency_samples());
            assert!(fx.latency_samples() > 0);
        }
        let mut fx = tamed(1.0);
        let late = fx.latency_samples() as usize;
        let (l, _) = run(&mut fx, &input, &other);
        let half = input.len() / 2;
        let (before, after) = (
            energy_at(&input[half - late..input.len() - late], 3_100.0),
            energy_at(&l[half..], 3_100.0),
        );
        assert!(
            crate::level::to_db(after / before) < -3.0,
            "⛔ Tame at full left the ringing where it was: {:.2} dB",
            crate::level::to_db(after / before)
        );
    }

    /// ⛔ **The engine's memory is held only by a strip that tames**
    /// (TASK-679D's rule): a strip whose Tame was never off zero has none, and
    /// is no later than it was.
    #[test]
    fn only_a_strip_that_tames_holds_the_engine() {
        for fx in [
            StripFx::new(RATE, BLOCK),
            strip(StripKnobs::default()),
            strip(with(ROOM, 0.5)),
            strip(compressor(-30.0, 4.0)),
        ] {
            assert!(fx.tame.is_none());
            assert_eq!(fx.latency_samples(), 0);
        }
        let fx = tamed(0.3);
        assert!(fx.tame.is_some());
        assert!(fx.param(TAME) == 0.3);
        // ⚠ Off zero it is in the path; a source alone is not.
        assert!(!StripKnobs {
            tame: 0.2,
            ..StripKnobs::default()
        }
        .is_bypass());
        assert!(StripKnobs {
            compressor_source: Source::SlowOptical.value(),
            ..StripKnobs::default()
        }
        .is_bypass());
        // ⚠ A new rate builds the engine again, at that rate.
        let before = fx.latency_samples();
        let mut fx = tamed(0.3);
        fx.prepare(96_000.0, BLOCK);
        assert!(fx.tame.is_some());
        assert!(fx.param(TAME) == 0.3);
        assert!(fx.latency_samples() > before);
        // ⚠ And beside a character's engine, the strip is as late as both.
        let both = strip(StripKnobs {
            tame: 0.3,
            heat: 0.5,
            heat_character: Character::Clip.value(),
            ..StripKnobs::default()
        });
        assert_eq!(
            both.latency_samples(),
            before + heated(Character::Clip, 0.5).latency_samples()
        );
    }

    /// ⛔ **Only Tame's first move off zero is kept off the audio thread** — it
    /// builds the engine, so the graph builds the strip fresh (the rack reads
    /// this answer). With the engine here Tame turns like any knob, down to
    /// zero and back, and the strip keeps the engine and its latency.
    #[test]
    fn only_tames_first_move_off_zero_is_made_off_the_audio_thread() {
        let fresh = StripFx::new(RATE, BLOCK);
        assert!(!fresh.param_is_realtime(TAME));
        assert!(fresh.param_is_realtime(COMPRESSOR_SOURCE));
        let mut fx = tamed(0.3);
        let late = fx.latency_samples();
        assert!(fx.param_is_realtime(TAME));
        fx.set_param(TAME, 0.0);
        assert!(fx.param_is_realtime(TAME));
        assert!(fx.tame.is_some());
        assert_eq!(fx.latency_samples(), late);
    }

    /// Runs `fx` a block at a time until Tame's fade has landed at zero, and
    /// answers where in `input` that was and what came out on the way.
    fn until_tame_rests(fx: &mut StripFx, input: &[f64], from: usize) -> (usize, Vec<f64>) {
        let mut at = from;
        let mut out = Vec::new();
        while !(fx.knobs[TAME].at_rest() && fx.tame_blend == 0.0) {
            let end = at + BLOCK;
            out.extend(run(fx, &input[at..end], &input[at..end]).0);
            at = end;
            assert!(
                at < from + 24_000,
                "Tame was still heard half a second after it was turned to 0"
            );
        }
        (at, out)
    }

    /// ⛔ **Turned to zero, Tame passes the dry sound to the bit, as late as
    /// the strip declared — and its engine is not run**: a knob left at zero
    /// pays for no spectrum.
    #[test]
    fn tame_at_zero_on_its_engine_is_the_dry_sound_and_runs_nothing() {
        let input = ringing(1.5);
        let mut fx = tamed(0.5);
        let late = fx.latency_samples() as usize;
        let split = 12_000;
        let _ = run(&mut fx, &input[..split], &input[..split]);
        fx.set_param(TAME, 0.0);
        let (landed, _) = until_tame_rests(&mut fx, &input, split);
        // ⚠ One more block, so every chunk of what is compared was at rest.
        let from = landed + BLOCK;
        let _ = run(&mut fx, &input[landed..from], &input[landed..from]);
        let (l, r) = run(&mut fx, &input[from..], &input[from..]);
        assert!(l.len() > 24_000, "too little was compared");
        for (n, (got_l, got_r)) in l.iter().zip(&r).enumerate() {
            let dry = input[from + n - late];
            assert!(
                got_l.to_bits() == dry.to_bits() && got_r.to_bits() == dry.to_bits(),
                "⛔ Tame at zero is not the dry sound, {late} late"
            );
        }
        assert!(fx.tame_cold, "⛔ at zero, the engine was still run");
        assert_eq!(fx.latency_samples() as usize, late);
    }

    /// ⛔ **Tame turned — up, to zero, and up again from zero — never clicks
    /// and never drops out.** ▶ Turned up from zero its engine starts from
    /// empty, and what a spectral device hands back first is its own silence:
    /// faded into at once, the part went away for as long as the device is
    /// late (43 ms). It is heard only once it has been fed that long.
    #[test]
    fn tame_turned_never_clicks_or_drops_out() {
        let input = sine(100.0, 3.5, 0.5);
        let steepest = 0.5 * core::f64::consts::TAU * 100.0 / RATE;
        let mut fx = tamed(0.2);
        let late = fx.latency_samples() as usize;
        let first = 24_120;
        let (mut out, _) = run(&mut fx, &input[..first], &input[..first]);
        fx.set_param(TAME, 1.0);
        let second = 48_120;
        out.extend(run(&mut fx, &input[first..second], &input[first..second]).0);
        fx.set_param(TAME, 0.0);
        let (landed, fading) = until_tame_rests(&mut fx, &input, second);
        out.extend(fading);
        let third = landed + 24_000;
        out.extend(run(&mut fx, &input[landed..third], &input[landed..third]).0);
        assert!(fx.tame_cold);
        fx.set_param(TAME, 0.8);
        out.extend(run(&mut fx, &input[third..], &input[third..]).0);
        assert!(!fx.tame_cold);
        assert!(fx.tame_blend == 1.0, "turned up again, it was never heard");
        // ⚠ Every step, from where the strip's own latency has passed.
        let worst = largest_step_from(&out, late + 1);
        assert!(
            worst <= 1.5 * steepest,
            "⛔ Tame turned: a sample stepped {worst:.4}; the sine never steps more than {steepest:.4}"
        );
        // ⚠ And the part never went away. A sine is one resonance, so Tame
        // brings it down, steadily, to where it leaves it; a period quieter
        // than that is the part gone.
        let periods: Vec<f64> = out[third..].chunks_exact(480).map(rms).collect();
        let settled = *periods.last().expect("it ran");
        assert!(settled > 0.01, "nothing was left of the sine: {settled:.4}");
        for (index, level) in periods.iter().enumerate() {
            assert!(
                *level > 0.9 * settled,
                "⛔ turned up from zero, the part dropped out: {level:.4} in period {index}, {settled:.4} once settled"
            );
        }
    }

    #[test]
    fn the_spec_is_the_strip_and_not_a_device_on_the_roster() {
        let fx = StripFx::new(RATE, BLOCK);
        assert_eq!(fx.spec().type_id, TYPE_ID);
        assert_eq!(fx.latency_samples(), 0);
        assert!(
            crate::registry::ALL
                .iter()
                .all(|spec| spec.type_id != TYPE_ID),
            "the strip's own section became a device a producer can browse"
        );
    }
}
