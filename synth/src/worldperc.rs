//! World and hand percussion: the shaken, scraped, rattled and gonged half of the
//! percussion family that `percussion.rs` does not cover.
//!
//! Three physical ideas drive everything in this file.
//!
//! **1. Rattles are clouds, not envelopes.** A cabasa, caxixi, maraca, sleigh
//! bell, rainstick or ocean drum is not one filtered noise burst — it is a few
//! hundred *individual* collisions between small hard bodies, each of which pings
//! a short resonance. Rendering them as noise through an envelope is instantly
//! recognisable as fake. Here every one of them is a `grain cloud`: a stochastic
//! train of micro-impulses whose rate and level follow a density envelope, each
//! impulse exciting a randomly chosen short-decay resonator. The particulate,
//! granular quality that results *is* the instrument.
//!
//! **2. Chinese gongs bend pitch while they decay.** The metal is thin enough
//! that the vibration amplitude is a significant fraction of the plate thickness,
//! so the restoring force is nonlinear and the effective stiffness — and hence
//! pitch — changes as the amplitude decays. Which direction it moves depends on
//! how the gong is hammered:
//!
//! * high opera gong (小锣, *xiao luo*): pitch **rises** after the strike,
//! * low opera gong (大锣, *da luo*): pitch **falls** after the strike.
//!
//! That up/down pair is the single most identifying feature of Chinese opera
//! percussion, and it is modelled explicitly with a glide envelope on the modes.
//!
//! The same nonlinearity in a large tam-tam pumps energy *upward* through the
//! mode set instead of bending one mode: a chau gong keeps getting brighter for a
//! second or two after the strike. That **bloom** is modelled by giving the high
//! partials a delayed, ramped noise drive rather than an impulse, so their energy
//! genuinely grows with time instead of decaying from t = 0.
//!
//! **3. Drum heads are Bessel, not harmonic.** Circular membranes ring at
//! `j_mn / j_01` = 1.000, 1.593, 2.135, 2.295, 2.653, 2.917, 3.155, 3.500 …, and
//! the strike radius weights each mode by the mode shape there — which is exactly
//! what separates an open tone from a rim slap. Pitch also relaxes downward over
//! the first tens of milliseconds because the head is stretched hardest at impact.
//!
//! Everything is built from two-pole resonators with poles strictly inside the
//! unit circle plus band-passed noise, so the module is unconditionally stable.
//! Partials above Nyquist are *dropped*, never clamped, so a dense gong bank
//! cannot alias a mode down into the wrong place.

use crate::note::semitones_to_ratio;
use crate::resonator::{Biquad, BodyPeak, Mode, OnePole};
use crate::rng::Rng;
use core::f32::consts::PI;

/// Ideal circular-membrane partials as `(azimuthal order m, ratio to the (0,1)
/// mode)`. The first eight are the ratios every hand drum in this file is built
/// from; the rest fill out the top of a large head.
const MEMBRANE: [(u8, f32); 13] = [
    (0, 1.000),
    (1, 1.593),
    (2, 2.135),
    (0, 2.295),
    (3, 2.653),
    (1, 2.917),
    (4, 3.155),
    (2, 3.500),
    (0, 3.598),
    (5, 3.647),
    (3, 4.059),
    (6, 4.131),
    (1, 4.230),
];

/// First zero of `J_0`. Multiply a membrane ratio by this to recover the Bessel
/// zero needed for the strike-position mode shape.
const J01: f32 = 2.4048;

/// Two thick bronze discs struck edge to edge (tingsha / zills). Very sparse,
/// strongly inharmonic, and almost undamped — they ring for seconds.
const TINGSHA: [f32; 6] = [1.0, 1.41, 2.13, 2.61, 3.42, 4.05];

/// A struck steel block. Dense low-order inharmonic set with a hard bright top.
const ANVIL_MODES: [f32; 7] = [1.0, 1.72, 2.61, 3.44, 4.90, 6.31, 8.12];

/// Hollow carved wooden shells (temple blocks / muyu). The slot couples the two
/// walls, so the partials sit closer together than a free bar's and the pitch is
/// audible despite the very short decay.
const TEMPLE: [f32; 5] = [1.0, 1.78, 2.94, 4.35, 5.86];
const WOODFISH_MODES: [f32; 4] = [1.0, 2.06, 3.31, 4.72];

/// Two hardwood shells cracking together. The 1–3 kHz cluster is what makes a
/// castanet read as wood rather than as a click.
const CASTANET: [f32; 4] = [1.0, 1.57, 2.13, 3.02];

/// Chinese opera gong. Hammered to a shallow dome, so it is pitch-definite but
/// still clearly inharmonic — unlike a tam-tam, you can hear its note.
const OPERA: [f32; 6] = [1.0, 1.86, 2.51, 3.42, 4.31, 5.60];

/// Nipple gong. The raised central boss mass-loads the centre and pulls the
/// partials into a near-harmonic series, which is why it is the one gong with a
/// definite, singable pitch.
const NIPPLE: [f32; 7] = [1.0, 2.0, 3.0, 4.0, 5.06, 6.18, 8.24];

/// A small closed sphere bell (sleigh bell, bell-tree bell).
const SMALL_BELL: [f32; 4] = [1.0, 1.62, 2.34, 3.47];

const MAX_PARTIALS: usize = 48;
const MAX_BANDS: usize = 5;
const MAX_BODY: usize = 4;
/// Samples between pitch-envelope coefficient updates; inaudibly fine at every
/// supported rate and keeps the retune cost off the per-sample path.
const CTL_DIV: u32 = 16;
/// Partials retuned per control tick. Bounds the worst-case transcendental cost
/// of a bending 48-mode bank to well under one `cos` per sample.
const RETUNE_CHUNK: usize = 12;
/// Reference pitch for key tracking: MIDI 60 plays the instrument at its
/// nominal size.
const KEY_REF_HZ: f32 = 261.6256;
/// Peak of `e^-2.6t - e^-9t` on `t in [0,1]`, inverted. Normalises the
/// rise-then-fall density envelope of a rainstick / ocean drum to unity.
const SHAPE_NORM: f32 = 2.33;

/// The world-percussion instruments this voice can become.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WorldPercKind {
    #[default]
    Cabasa,
    Caxixi,
    Castanets,
    Vibraslap,
    Maracas,
    SleighBells,
    FingerCymbals,
    BellTree,
    TempleBlocks,
    WoodFish,
    Anvil,
    RainStick,
    OceanDrum,
    Darbuka,
    Riq,
    FrameDrum,
    TalkingDrum,
    Udu,
    Surdo,
    Timbale,
    Cuica,
    Berimbau,
    ChauGong,
    OperaGongHigh,
    OperaGongLow,
    WindGong,
    NippleGong,
}

impl WorldPercKind {
    /// Every variant, in menu order.
    pub const ALL: &'static [WorldPercKind] = &[
        WorldPercKind::Cabasa,
        WorldPercKind::Caxixi,
        WorldPercKind::Castanets,
        WorldPercKind::Vibraslap,
        WorldPercKind::Maracas,
        WorldPercKind::SleighBells,
        WorldPercKind::FingerCymbals,
        WorldPercKind::BellTree,
        WorldPercKind::TempleBlocks,
        WorldPercKind::WoodFish,
        WorldPercKind::Anvil,
        WorldPercKind::RainStick,
        WorldPercKind::OceanDrum,
        WorldPercKind::Darbuka,
        WorldPercKind::Riq,
        WorldPercKind::FrameDrum,
        WorldPercKind::TalkingDrum,
        WorldPercKind::Udu,
        WorldPercKind::Surdo,
        WorldPercKind::Timbale,
        WorldPercKind::Cuica,
        WorldPercKind::Berimbau,
        WorldPercKind::ChauGong,
        WorldPercKind::OperaGongHigh,
        WorldPercKind::OperaGongLow,
        WorldPercKind::WindGong,
        WorldPercKind::NippleGong,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            WorldPercKind::Cabasa => "Cabasa",
            WorldPercKind::Caxixi => "Caxixi",
            WorldPercKind::Castanets => "Castanets",
            WorldPercKind::Vibraslap => "Vibraslap",
            WorldPercKind::Maracas => "Maracas",
            WorldPercKind::SleighBells => "Sleigh Bells",
            WorldPercKind::FingerCymbals => "Finger Cymbals",
            WorldPercKind::BellTree => "Bell Tree",
            WorldPercKind::TempleBlocks => "Temple Blocks",
            WorldPercKind::WoodFish => "Wood Fish",
            WorldPercKind::Anvil => "Anvil",
            WorldPercKind::RainStick => "Rain Stick",
            WorldPercKind::OceanDrum => "Ocean Drum",
            WorldPercKind::Darbuka => "Darbuka",
            WorldPercKind::Riq => "Riq",
            WorldPercKind::FrameDrum => "Frame Drum",
            WorldPercKind::TalkingDrum => "Talking Drum",
            WorldPercKind::Udu => "Udu",
            WorldPercKind::Surdo => "Surdo",
            WorldPercKind::Timbale => "Timbale",
            WorldPercKind::Cuica => "Cuica",
            WorldPercKind::Berimbau => "Berimbau",
            WorldPercKind::ChauGong => "Chau Gong",
            WorldPercKind::OperaGongHigh => "Opera Gong High",
            WorldPercKind::OperaGongLow => "Opera Gong Low",
            WorldPercKind::WindGong => "Wind Gong",
            WorldPercKind::NippleGong => "Nipple Gong",
        }
    }

    /// One short sentence for the instrument browser.
    pub fn description(&self) -> &'static str {
        match self {
            WorldPercKind::Cabasa => {
                "Steel ball chain rattling on a ridged cylinder: a dry, bright metallic chh."
            }
            WorldPercKind::Caxixi => {
                "Woven basket of seeds slapping a flat gourd base; woodier and darker than a cabasa."
            }
            WorldPercKind::Castanets => {
                "Two hard shells cracking together, with a roll and flam articulation."
            }
            WorldPercKind::Vibraslap => {
                "Struck wooden ball driving loose metal pins into a long, chaotic buzzing rattle."
            }
            WorldPercKind::Maracas => {
                "Seeds hitting a hollow shell, with the double-stroke attack of a real maraca."
            }
            WorldPercKind::SleighBells => {
                "A dense cluster of tiny tuned sphere bells shaken together."
            }
            WorldPercKind::FingerCymbals => {
                "Small thick bronze discs that ring long and pure, beating against each other."
            }
            WorldPercKind::BellTree => {
                "A rapid glissando up a rack of small bells; reverse it for a downward sweep."
            }
            WorldPercKind::TempleBlocks => {
                "Hollow carved wooden shells with a short, pitched, woody knock."
            }
            WorldPercKind::WoodFish => "Low dull muyu block: a hollow, damped wooden tok.",
            WorldPercKind::Anvil => "A struck steel block: hard, bright, ringing metallic clang.",
            WorldPercKind::RainStick => {
                "Seeds cascading down a thorned tube, swelling and thinning over several seconds."
            }
            WorldPercKind::OceanDrum => {
                "Beads rolling between two heads in a slow, washing low-frequency surge."
            }
            WorldPercKind::Darbuka => {
                "Goblet drum with a ringing doum and a sharp ceramic tek at the rim."
            }
            WorldPercKind::Riq => {
                "High-tuned Arabic frame drum with a bright ring of brass jingles."
            }
            WorldPercKind::FrameDrum => {
                "Large shallow hand frame drum: a deep open tone and a dry wooden rim slap."
            }
            WorldPercKind::TalkingDrum => {
                "Hourglass drum whose squeezed tension cords bend the pitch expressively."
            }
            WorldPercKind::Udu => {
                "Clay pot drum: a deep hollow Helmholtz boom under a dry clay slap."
            }
            WorldPercKind::Surdo => "Brazilian bass drum with a long, deep, pitch-dropping boom.",
            WorldPercKind::Timbale => {
                "Metal-shelled, high-tuned Cuban drum with a cracking rim shot."
            }
            WorldPercKind::Cuica => {
                "Friction drum whose rubbed stick makes a squeaky, almost vocal glissando."
            }
            WorldPercKind::Berimbau => {
                "Struck steel bow string over a gourd; the coin raises the pitch a step."
            }
            WorldPercKind::ChauGong => {
                "Huge tam-tam whose shimmering inharmonic wash blooms upward for seconds."
            }
            WorldPercKind::OperaGongHigh => {
                "Chinese opera gong whose pitch glides UP after the strike."
            }
            WorldPercKind::OperaGongLow => {
                "Chinese opera gong whose pitch glides DOWN after the strike."
            }
            WorldPercKind::WindGong => "Thin bronze wind gong: a fast, bright, short-lived bloom.",
            WorldPercKind::NippleGong => {
                "Bossed gong with a clear definite pitch and a long harmonic ring."
            }
        }
    }

    /// Nominal fundamental in Hz for an ordinary-sized instrument, before tuning
    /// and key tracking. For the rattles this is the centre of the grain band
    /// rather than a pitch you can sing.
    fn nominal_hz(&self) -> f32 {
        match self {
            WorldPercKind::Cabasa => 5000.0,
            WorldPercKind::Caxixi => 1800.0,
            WorldPercKind::Castanets => 1500.0,
            WorldPercKind::Vibraslap => 2400.0,
            WorldPercKind::Maracas => 4200.0,
            WorldPercKind::SleighBells => 2300.0,
            WorldPercKind::FingerCymbals => 2600.0,
            WorldPercKind::BellTree => 2000.0,
            WorldPercKind::TempleBlocks => 440.0,
            WorldPercKind::WoodFish => 300.0,
            WorldPercKind::Anvil => 1100.0,
            WorldPercKind::RainStick => 3000.0,
            WorldPercKind::OceanDrum => 500.0,
            WorldPercKind::Darbuka => 260.0,
            WorldPercKind::Riq => 520.0,
            WorldPercKind::FrameDrum => 130.0,
            WorldPercKind::TalkingDrum => 180.0,
            WorldPercKind::Udu => 95.0,
            WorldPercKind::Surdo => 62.0,
            WorldPercKind::Timbale => 330.0,
            WorldPercKind::Cuica => 240.0,
            WorldPercKind::Berimbau => 150.0,
            WorldPercKind::ChauGong => 60.0,
            WorldPercKind::OperaGongHigh => 1050.0,
            WorldPercKind::OperaGongLow => 320.0,
            WorldPercKind::WindGong => 110.0,
            WorldPercKind::NippleGong => 200.0,
        }
    }

    /// Nominal contact-time corner in Hz at medium hardness and velocity. A hard
    /// small striker (castanet shell, steel chain) has a very short contact and a
    /// bright spectrum; a hand on a big head has a long one and a dark spectrum.
    fn strike_fc(&self) -> f32 {
        match self {
            WorldPercKind::Cabasa | WorldPercKind::Maracas => 9000.0,
            WorldPercKind::Castanets | WorldPercKind::Anvil => 7500.0,
            WorldPercKind::SleighBells
            | WorldPercKind::FingerCymbals
            | WorldPercKind::BellTree
            | WorldPercKind::RainStick => 8000.0,
            WorldPercKind::Caxixi | WorldPercKind::Vibraslap => 6000.0,
            WorldPercKind::WindGong => 5000.0,
            WorldPercKind::Timbale => 3600.0,
            WorldPercKind::OperaGongHigh => 3500.0,
            WorldPercKind::Riq => 3200.0,
            WorldPercKind::TempleBlocks | WorldPercKind::Berimbau | WorldPercKind::ChauGong => {
                3000.0
            }
            WorldPercKind::Darbuka => 2600.0,
            WorldPercKind::OceanDrum | WorldPercKind::OperaGongLow | WorldPercKind::NippleGong => {
                2500.0
            }
            WorldPercKind::TalkingDrum => 2000.0,
            WorldPercKind::WoodFish => 1800.0,
            WorldPercKind::FrameDrum => 1500.0,
            WorldPercKind::Cuica => 1400.0,
            WorldPercKind::Udu => 1200.0,
            WorldPercKind::Surdo => 900.0,
        }
    }

    /// Instruments a player physically stops on release. Everything else is a
    /// one-shot and is allowed to ring past `note_off`.
    fn chokes_on_release(&self) -> bool {
        matches!(
            self,
            WorldPercKind::Cuica | WorldPercKind::RainStick | WorldPercKind::OceanDrum
        )
    }

    /// Choke time in seconds for the kinds that respond to `note_off`.
    fn choke_time(&self) -> f32 {
        match self {
            WorldPercKind::Cuica => 0.05,
            _ => 0.25,
        }
    }
}

/// Controls shared by every Kind. One voice type serves all of them by switching
/// internal constants on `kind`.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WorldPercParams {
    pub kind: WorldPercKind,
    /// Tuning offset in semitones on top of the nominal size.
    pub tune: f32,
    /// How much the played MIDI note scales the instrument. 1.0 = fully
    /// chromatic, 0.0 = the same hit everywhere on the keyboard.
    pub key_track: f32,
    /// Multiplier on every partial, band and cloud decay time.
    pub decay: f32,
    /// Strike hardness. Shortens the modelled contact time, so it brightens the
    /// excitation rather than merely raising the level. Sums with velocity.
    pub brightness: f32,
    /// 0 = open tone (centre strike, long ring), 1 = slap / rim / muted. Also
    /// selects the castanet roll, the riq jingle shake, the berimbau coin and
    /// the bell tree's sweep direction.
    pub articulation: f32,
    /// Grain rate multiplier for the stochastic rattles. Higher is a faster,
    /// denser shake; lower lets the individual collisions be heard.
    pub density: f32,
    /// Scales the characteristic pitch glide: the opera gongs' rise and fall,
    /// the talking drum's squeeze, the cuica's vocal sweep, and the downward
    /// tension relaxation of every drum head. Negative inverts it.
    pub pitch_bend: f32,
    /// Scales the upward spectral bloom of the tam-tam and wind gong — how much
    /// energy the nonlinear plate pumps into its high partials after the strike.
    pub bloom: f32,
    /// Level of the noise layer: shell slaps, stick clicks, jingle wash.
    pub noise: f32,
    /// Per-hit variation in strike position, detune, timing and level.
    pub humanize: f32,
    /// Output level.
    pub level: f32,
}

impl Default for WorldPercParams {
    fn default() -> Self {
        WorldPercParams {
            kind: WorldPercKind::Cabasa,
            tune: 0.0,
            key_track: 1.0,
            decay: 1.0,
            brightness: 0.5,
            articulation: 0.0,
            density: 1.0,
            pitch_bend: 1.0,
            bloom: 1.0,
            noise: 1.0,
            humanize: 0.6,
            level: 1.0,
        }
    }
}

/// One resonant partial. Beyond the raw `Mode` it carries what is needed to be
/// excited *late* (bell-tree glissando, gong bloom), *continuously* (gong bloom,
/// cuica friction) or *repeatedly* (grain clouds, castanet rolls).
#[derive(Clone, Copy, Default)]
struct Partial {
    mode: Mode,
    /// Frequency before the pitch envelope is applied.
    freq: f32,
    t60: f32,
    /// Relative amplitude, normalised so the bank sums to 1.
    weight: f32,
    /// `sin(w)`: an impulse of `A*sin(w)` into a two-pole resonator produces a
    /// sinusoid of peak `A`, so this stops low partials from exploding.
    inj_scale: f32,
    /// The reciprocal of this resonator's white-noise *voltage* gain, so a
    /// unit-variance drive settles at unit amplitude whatever the mode's
    /// frequency and decay. See `add_driven` — the frequency term matters far
    /// more than the decay term and omitting it over-drives a low, long mode by
    /// two orders of magnitude.
    drive_scale: f32,
    inject: f32,
    /// Pole radius. Kept so `drive_scale` can be recomputed when the pitch
    /// envelope moves the mode.
    pole_r: f32,
    /// Samples until the initial excitation.
    delay: u32,
    /// Impulse amplitude at onset, relative to `weight`.
    strike: f32,
    /// Continuous noise-drive amplitude during the drive window (0 = struck only).
    drive: f32,
    drive_env: f32,
    drive_up: f32,
    drive_left: u32,
}

/// A band of shaped noise with attack/decay: shell slaps, stick clicks, the
/// broadband spray of a rattle, jingle wash.
#[derive(Clone, Copy, Default)]
struct Band {
    bp: Biquad,
    amp: f32,
    rise: f32,
    rise_k: f32,
    fall: f32,
    fall_k: f32,
    delay: u32,
}

/// A single world-percussion hit.
pub struct WorldPercVoice {
    sr: f32,
    kind: WorldPercKind,
    partials: [Partial; MAX_PARTIALS],
    n_partials: usize,
    bands: [Band; MAX_BANDS],
    n_bands: usize,
    body: [Biquad; MAX_BODY],
    n_body: usize,
    /// Per-voice noise source, reseeded from the caller's RNG at note_on so
    /// `render` never needs one passed in.
    rng: Rng,

    // --- pitch glide -------------------------------------------------------
    /// Semitone offset at t = 0 and asymptotically. `bend_env` runs 1 -> 0, so
    /// the pitch travels from `bend_a` to `bend_b`. Membranes use (+drop, 0);
    /// the opera gongs use (0, +/-glide).
    bend_a: f32,
    bend_b: f32,
    bend_env: f32,
    bend_k: f32,
    bend_active: bool,
    /// Pitch multiplier from the producer's wheel. 1.0 is unbent.
    ///
    /// ⚠ **`wheel_bend`, not `bend`, and the name is load-bearing.** `bend_a`,
    /// `bend_b` and `bend_env` above are this engine's *own* pitch glide — the
    /// cuica's thumb, the talking drum's squeeze. Two different pitch bends
    /// under one name in one file is a mistake waiting to be made.
    wheel_bend: f32,
    /// Slow pitch wobble, in semitones — the cuica's vocal warble.
    wob_depth: f32,
    wob_inc: f32,
    wob_phase: f32,
    ctl: u32,
    retune_cursor: usize,

    // --- stochastic grain cloud -------------------------------------------
    /// Partial index range the grains are allowed to excite.
    grain_lo: usize,
    grain_hi: usize,
    cloud_left: u32,
    cloud_env: f32,
    cloud_k: f32,
    /// Rise-then-fall density (rainstick, ocean drum) instead of plain decay.
    cloud_shaped: bool,
    cloud_slow: f32,
    cloud_slow_k: f32,
    cloud_fast: f32,
    cloud_fast_k: f32,
    rate0: f32,
    rate1: f32,
    grain_timer: f32,
    grain_amp: f32,
    grain_jitter: f32,
    grain_click: f32,
    cloud_burst: u32,

    // --- restrike (castanet roll, maraca double stroke) --------------------
    restrike_left: u32,
    restrike_timer: u32,
    restrike_period: f32,
    restrike_spread: f32,
    rs_modal: f32,
    rs_cloud: f32,
    rs_decay: f32,

    // --- excitation / mix --------------------------------------------------
    drive_lp: OnePole,
    drive_any: bool,
    modal_gain: f32,
    noise_gain: f32,
    gain: f32,
    choke: f32,
    choke_k: f32,
    choking: bool,
    active: bool,
    age: u32,
    min_life: u32,
    max_life: u32,
    /// Age at which the hard-lifetime fade-out starts. The cap can land on a
    /// tail that is still ringing (a 4x-decay tam-tam is still at -38 dBFS when
    /// it expires), and stopping there is a step discontinuity — an audible
    /// click, not a decay.
    fade_at: u32,
    fade_k: f32,
    tail_s: f32,
    quiet: u32,
    quiet_limit: u32,
}

impl WorldPercVoice {
    pub fn new(sample_rate: f32) -> Self {
        WorldPercVoice {
            sr: ctl(sample_rate, 48_000.0, 8000.0, 384_000.0),
            kind: WorldPercKind::Cabasa,
            partials: [Partial::default(); MAX_PARTIALS],
            n_partials: 0,
            bands: [Band::default(); MAX_BANDS],
            n_bands: 0,
            body: [Biquad::default(); MAX_BODY],
            n_body: 0,
            rng: Rng::new(0x7A15_C0DE),
            bend_a: 0.0,
            bend_b: 0.0,
            bend_env: 0.0,
            bend_k: 0.0,
            bend_active: false,
            wheel_bend: 1.0,
            wob_depth: 0.0,
            wob_inc: 0.0,
            wob_phase: 0.0,
            ctl: 0,
            retune_cursor: 0,
            grain_lo: 0,
            grain_hi: 0,
            cloud_left: 0,
            cloud_env: 0.0,
            cloud_k: 0.0,
            cloud_shaped: false,
            cloud_slow: 0.0,
            cloud_slow_k: 0.0,
            cloud_fast: 0.0,
            cloud_fast_k: 0.0,
            rate0: 0.0,
            rate1: 0.0,
            grain_timer: 0.0,
            grain_amp: 0.0,
            grain_jitter: 0.0,
            grain_click: 0.0,
            cloud_burst: 0,
            restrike_left: 0,
            restrike_timer: 0,
            restrike_period: 0.0,
            restrike_spread: 0.0,
            rs_modal: 0.0,
            rs_cloud: 0.0,
            rs_decay: 0.7,
            drive_lp: OnePole::default(),
            drive_any: false,
            modal_gain: 1.0,
            noise_gain: 1.0,
            gain: 0.0,
            choke: 1.0,
            choke_k: 1.0,
            choking: false,
            active: false,
            age: 0,
            min_life: 0,
            max_life: 0,
            fade_at: u32::MAX,
            fade_k: 1.0,
            tail_s: 0.0,
            quiet: 0,
            quiet_limit: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = ctl(sr, 48_000.0, 8000.0, 384_000.0);
        self.reset();
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn reset(&mut self) {
        for p in self.partials.iter_mut() {
            *p = Partial::default();
        }
        for b in self.bands.iter_mut() {
            *b = Band::default();
        }
        for f in self.body.iter_mut() {
            f.reset();
        }
        self.n_partials = 0;
        self.n_bands = 0;
        self.n_body = 0;
        self.bend_a = 0.0;
        self.bend_b = 0.0;
        self.bend_env = 0.0;
        self.bend_active = false;
        self.wheel_bend = 1.0;
        self.wob_depth = 0.0;
        self.wob_inc = 0.0;
        self.wob_phase = 0.0;
        self.ctl = 0;
        self.retune_cursor = 0;
        self.grain_lo = 0;
        self.grain_hi = 0;
        self.cloud_left = 0;
        self.cloud_env = 0.0;
        self.cloud_shaped = false;
        self.cloud_slow = 0.0;
        self.cloud_fast = 0.0;
        self.grain_timer = 0.0;
        self.grain_amp = 0.0;
        self.grain_click = 0.0;
        self.cloud_burst = 0;
        self.restrike_left = 0;
        self.restrike_timer = 0;
        self.rs_modal = 0.0;
        self.rs_cloud = 0.0;
        self.drive_lp.reset();
        self.drive_any = false;
        self.modal_gain = 1.0;
        self.noise_gain = 1.0;
        self.gain = 0.0;
        self.choke = 1.0;
        self.choking = false;
        self.active = false;
        self.age = 0;
        self.min_life = 0;
        self.max_life = 0;
        self.fade_at = u32::MAX;
        self.fade_k = 1.0;
        self.tail_s = 0.0;
        self.quiet = 0;
    }

    /// A one-shot only responds to `note_off` if it is the kind of instrument a
    /// player can physically stop: the cuica's stick, a tipped rainstick.
    pub fn note_off(&mut self) {
        if self.kind.chokes_on_release() && self.active && !self.choking {
            self.choking = true;
            self.choke_k = (-6.9078 / (self.kind.choke_time() * self.sr).max(1.0)).exp();
        }
    }

    /// Retune the whole bank to `ratio` x its struck pitch.
    ///
    /// ⚠ **`set_wheel_bend`, because `set_bend` is taken** — by this
    /// engine's own glide, three arguments and semitones. The two are
    /// different things and they are named differently.
    ///
    /// ⚠ **Retuned here rather than deferred to `render`.** `retune_all`
    /// takes no parameters, so a deferral would buy nothing and cost a
    /// float compare on every sample of every voice.
    ///
    /// ⚠ **Except while the glide is running**, which sweeps the whole
    /// bank in chunks anyway and will pick this up — and going round it
    /// would blow the chunking budget `retune_range` exists to hold.
    pub fn set_wheel_bend(&mut self, ratio: f32) {
        if !ratio.is_finite() || ratio <= 0.0 || ratio == self.wheel_bend {
            return;
        }
        self.wheel_bend = ratio;
        if !self.bend_active {
            self.retune_all();
        }
    }
}

// ---------------------------------------------------------------------------
// Construction helpers. All of this runs at note_on only.
// ---------------------------------------------------------------------------

impl WorldPercVoice {
    /// Add a struck partial. Returns silently if the bank is full, the mode is
    /// inaudible, or the frequency is at or above Nyquist — a mode that cannot
    /// be represented is *dropped*, never folded down to a wrong frequency.
    fn add_partial(&mut self, freq: f32, t60: f32, amp: f32, delay_s: f32) {
        self.add_driven(freq, t60, amp, delay_s, 1.0, 0.0, 0.0);
    }

    /// Add a partial that is optionally struck at onset and optionally driven by
    /// filtered noise for `drive_s` seconds afterwards. The drive is how the gong
    /// bloom and the cuica's friction excitation are produced.
    #[allow(clippy::too_many_arguments)]
    fn add_driven(
        &mut self,
        freq: f32,
        t60: f32,
        amp: f32,
        delay_s: f32,
        strike: f32,
        drive: f32,
        drive_s: f32,
    ) {
        if self.n_partials >= MAX_PARTIALS
            || !freq.is_finite()
            || !amp.is_finite()
            || !t60.is_finite()
        {
            return;
        }
        if freq < 5.0 || freq > self.sr * 0.45 || amp <= 1e-5 {
            return;
        }
        let t = t60.clamp(0.002, 14.0);
        let w = 2.0 * PI * freq / self.sr;
        // Pole radius for this T60; `1 - r` sets how hard a noise drive has to
        // push to reach unit amplitude.
        let r = (-6.9078 / (t * self.sr)).exp();
        let d = delay_s.max(0.0);
        let ds = drive_s.max(0.0);
        let i = self.n_partials;
        let p = &mut self.partials[i];
        *p = Partial::default();
        p.mode.set(freq, t, self.sr);
        p.freq = freq;
        p.t60 = t;
        p.weight = amp;
        p.inj_scale = w.sin().max(1e-4);
        p.pole_r = r;
        p.drive_scale = noise_norm(w, r);
        p.delay = ((d * self.sr) as u32).max(1);
        p.strike = strike;
        p.drive = drive;
        // Reach ~95% of the drive level by the end of the window, so a bloom
        // grows audibly rather than switching on.
        p.drive_up = 1.0 - (-3.0 / (ds * self.sr).max(1.0)).exp();
        p.drive_left = (ds * self.sr) as u32;
        if drive > 0.0 {
            self.drive_any = true;
        }
        self.n_partials += 1;
        self.tail_s = self.tail_s.max(d + ds + t);
    }

    fn add_band(&mut self, freq: f32, q: f32, amp: f32, attack: f32, t60: f32, delay_s: f32) {
        if self.n_bands >= MAX_BANDS || !freq.is_finite() || !amp.is_finite() || amp <= 1e-4 {
            return;
        }
        let f = freq.clamp(20.0, self.sr * 0.45);
        let t = t60.clamp(0.001, 12.0);
        let a = attack.clamp(2e-5, 1.0);
        let d = delay_s.max(0.0);
        let sr = self.sr;
        let b = &mut self.bands[self.n_bands];
        *b = Band::default();
        b.bp.bandpass(f, q.max(0.2), sr);
        b.amp = amp;
        b.rise_k = 1.0 - (-1.0 / (a * sr).max(1.0)).exp();
        b.fall = 1.0;
        b.fall_k = (-6.9078 / (t * sr).max(1.0)).exp();
        b.delay = (d * sr) as u32;
        self.n_bands += 1;
        self.tail_s = self.tail_s.max(d + a + t);
    }

    /// Fixed body resonances — shell, gourd, air cavity, vocal-like formants.
    /// These deliberately do not track the played pitch.
    fn set_body(&mut self, peaks: &[BodyPeak]) {
        self.n_body = 0;
        for bp in peaks.iter().take(MAX_BODY) {
            if !bp.freq.is_finite() || bp.gain_db.abs() < 0.05 {
                continue;
            }
            let mut b = Biquad::default();
            b.peaking(bp.freq, bp.q, bp.gain_db.clamp(-24.0, 15.0), self.sr);
            self.body[self.n_body] = b;
            self.n_body += 1;
        }
    }

    /// Ideal circular membrane. `pos` is the strike radius as a fraction of the
    /// head radius: the mode-shape weighting there is what turns a centre strike
    /// into a boomy open tone and an edge strike into a slap.
    #[allow(clippy::too_many_arguments)]
    fn membrane(
        &mut self,
        base: f32,
        pos: f32,
        fc: f32,
        t60: f32,
        damp: f32,
        amp: f32,
        hum: f32,
        r: &mut Rng,
    ) {
        let pos = pos.clamp(0.05, 0.98);
        for &(m, ratio) in MEMBRANE.iter() {
            // Real heads are never perfectly circular, so degenerate mode pairs
            // split by a few cents. This is most of why two hits differ.
            let split = 1.0 + 0.007 * hum * r.bipolar();
            let f = base * ratio * split;
            let shape = if m == 0 {
                bessel_j0(ratio * J01 * pos).abs()
            } else {
                // J_m(x) ~ (x/2)^m / m! near the centre: high-order modes are
                // simply not there unless you hit near the rim.
                pos.powf(m as f32 * 0.7)
            };
            self.add_partial(f, t60 * ratio.powf(-damp), amp * shape * excite(f, fc), 0.0);
        }
    }

    /// Plain inharmonic partial set with no strike-position model: bars, bells,
    /// blocks, plates, gongs.
    #[allow(clippy::too_many_arguments)]
    fn ratio_bank(
        &mut self,
        base: f32,
        ratios: &[f32],
        fc: f32,
        t60: f32,
        damp: f32,
        amp: f32,
        detune: f32,
        amp_jit: f32,
        r: &mut Rng,
    ) {
        let j = amp_jit.clamp(0.0, 0.9);
        for &ratio in ratios {
            let f = base * ratio * (1.0 + detune * r.bipolar());
            // The exact contact point and grip move from stroke to stroke, so
            // both the excitation of each mode and how hard the hand damps it
            // change every hit — the balance of the bank, not just its level.
            let t = t60 * ratio.max(0.05).powf(-damp) * (1.0 + 0.45 * j * r.bipolar());
            self.add_partial(f, t, amp * excite(f, fc) * (1.0 + j * r.bipolar()), 0.0);
        }
    }

    /// A dense, irregular cloud of modes across a frequency span — the only
    /// practical stand-in for the hundreds of closely spaced modes of a gong, a
    /// jingle ring or a rattle. Returns the index range that was added.
    #[allow(clippy::too_many_arguments)]
    fn dense(
        &mut self,
        lo: f32,
        hi: f32,
        count: usize,
        t60_lo: f32,
        t60_hi: f32,
        amp: f32,
        spread_s: f32,
        r: &mut Rng,
    ) -> (usize, usize) {
        let start = self.n_partials;
        if count == 0 || lo <= 0.0 || hi <= lo {
            return (start, start);
        }
        let span = hi / lo;
        let each = amp / count as f32;
        for i in 0..count {
            let t = (i as f32 + 0.5) / count as f32;
            let f = lo * span.powf(t) * (1.0 + 0.10 * r.bipolar());
            let t60 = (t60_lo + (t60_hi - t60_lo) * t) * r.range(0.7, 1.3);
            self.add_partial(f, t60, each * r.range(0.6, 1.4), r.range(0.0, spread_s));
        }
        (start, self.n_partials)
    }

    /// The tam-tam bloom. Partials below `bloom_from` are struck and decay from
    /// t = 0; every partial above it is instead given a *delayed, ramped* noise
    /// drive, later the higher it sits, so its energy grows over the first
    /// second or two. That upward transfer is why a tam-tam swells instead of
    /// just fading, and it is a real nonlinear effect in a thin bronze plate.
    #[allow(clippy::too_many_arguments)]
    fn gong_bloom(
        &mut self,
        lo: f32,
        hi: f32,
        count: usize,
        bloom_from: f32,
        bloom_span_s: f32,
        t60_lo: f32,
        t60_hi: f32,
        amp: f32,
        drive: f32,
        r: &mut Rng,
    ) {
        if count == 0 || hi <= lo || lo <= 0.0 {
            return;
        }
        let span = hi / lo;
        let each = amp / count as f32;
        let top = (hi / bloom_from).max(1.05).ln();
        for i in 0..count {
            let t = (i as f32 + 0.5) / count as f32;
            let f = lo * span.powf(t) * (1.0 + 0.09 * r.bipolar());
            let t60 = (t60_lo + (t60_hi - t60_lo) * t) * r.range(0.75, 1.3);
            let a = each * r.range(0.6, 1.4);
            if f <= bloom_from {
                self.add_partial(f, t60, a, 0.0);
            } else {
                // Onset time rises with log-frequency: the energy walks up the
                // spectrum rather than arriving everywhere at once.
                let u = ((f / bloom_from).ln() / top).clamp(0.0, 1.0);
                let start = bloom_span_s * u * r.range(0.45, 1.25);
                let win = bloom_span_s * r.range(0.5, 1.1) + 0.15;
                self.add_driven(f, t60, a, start, 0.10, drive * r.range(0.6, 1.4), win);
            }
        }
    }

    /// Arm the stochastic grain cloud over the partial range `[grain_lo,
    /// grain_hi)`. `rate0`/`rate1` are grains per second at the start and end of
    /// the cloud; `level` is the target peak amplitude, divided down by the
    /// expected number of simultaneously ringing grains so that a denser shake
    /// gets busier rather than louder.
    #[allow(clippy::too_many_arguments)]
    fn arm_cloud(
        &mut self,
        rate0: f32,
        rate1: f32,
        dur_s: f32,
        level: f32,
        jitter: f32,
        click: f32,
        shaped: bool,
    ) {
        if self.grain_hi <= self.grain_lo {
            return;
        }
        let n = (self.grain_hi - self.grain_lo) as f32;
        let mean_t: f32 = self.partials[self.grain_lo..self.grain_hi]
            .iter()
            .map(|p| p.t60)
            .sum::<f32>()
            / n;
        // `r0` becomes the upper bound of the next clamp, and a NaN bound is a
        // panic rather than a wrong number, so it is filtered here as well as at
        // the parameter boundary.
        let r0 = ctl(rate0, 200.0, 2.0, self.sr * 0.2);
        let dur = ctl(dur_s, 0.2, 0.005, 12.0);
        let mean_t = ctl(mean_t, 0.02, 0.001, 14.0);
        let level = ctl(level, 0.5, 0.0, 4.0);
        let overlap = (r0 * mean_t).max(1.0);
        self.grain_amp = level / overlap.sqrt();
        self.rate0 = r0;
        self.rate1 = ctl(rate1, r0, 2.0, r0);
        self.cloud_burst = (dur * self.sr) as u32;
        self.cloud_left = self.cloud_burst;
        self.cloud_shaped = shaped;
        let n_samp = (dur * self.sr).max(1.0);
        self.cloud_env = 1.0;
        self.cloud_k = (-4.0 / n_samp).exp();
        self.cloud_slow = 1.0;
        self.cloud_fast = 1.0;
        self.cloud_slow_k = (-2.6 / n_samp).exp();
        self.cloud_fast_k = (-9.0 / n_samp).exp();
        self.grain_jitter = ctl(jitter, 0.5, 0.0, 0.95);
        self.grain_click = ctl(click, 0.0, 0.0, 4.0);
        self.grain_timer = 1.0;
        self.tail_s = self.tail_s.max(dur + mean_t);
    }

    /// Schedule repeat strokes: the pairs and triplets of a castanet roll, the
    /// second shell hit of a maraca stroke.
    fn arm_restrike(
        &mut self,
        count: u32,
        gap_s: f32,
        modal: f32,
        cloud: f32,
        decay: f32,
        spread: f32,
    ) {
        if count == 0 {
            return;
        }
        self.restrike_left = count;
        self.restrike_period = (gap_s.max(0.002) * self.sr).max(4.0);
        self.restrike_timer = self.restrike_period as u32;
        self.rs_modal = modal;
        self.rs_cloud = cloud;
        self.rs_decay = decay.clamp(0.1, 1.2);
        self.restrike_spread = spread.clamp(0.0, 0.8);
        self.tail_s += gap_s * count as f32;
    }

    /// Normalise so the partial weights sum to 1. The bank is a sum of sinusoids
    /// that all start at zero phase, so this bounds the modal layer's peak at 1
    /// regardless of how many modes a Kind uses.
    fn normalize(&mut self) {
        let sum: f32 = self.partials[..self.n_partials]
            .iter()
            .map(|p| p.weight.abs())
            .sum();
        if sum > 1e-6 {
            let inv = 1.0 / sum;
            for p in self.partials[..self.n_partials].iter_mut() {
                p.weight *= inv;
            }
        }
    }

    /// Configure the glide envelope: pitch travels from `a` to `b` semitones with
    /// time constant `tau`.
    fn set_bend(&mut self, a: f32, b: f32, tau: f32) {
        if a.abs() < 1e-3 && b.abs() < 1e-3 {
            return;
        }
        self.bend_a = a.clamp(-24.0, 24.0);
        self.bend_b = b.clamp(-24.0, 24.0);
        self.bend_env = 1.0;
        self.bend_k = (-1.0 / (tau.max(0.002) * self.sr)).exp();
        self.bend_active = true;
        // The modes were built at their nominal frequency; move them to the
        // starting offset before the first sample is rendered.
        self.retune_all();
    }
}

/// Bring a host-supplied control into range, substituting `def` for a
/// non-finite value.
///
/// This is not defensive decoration. `f32::clamp` **panics** when either bound
/// is NaN, and several bounds in this file are computed from parameters, so a
/// single NaN arriving from an automation lane or a corrupt preset would abort
/// the audio thread rather than merely sounding wrong. Every parameter is
/// funnelled through here exactly once, at `note_on`.
#[inline]
fn ctl(x: f32, def: f32, lo: f32, hi: f32) -> f32 {
    if x.is_finite() {
        x.clamp(lo, hi)
    } else {
        def
    }
}

/// Reciprocal white-noise *voltage* gain of the two-pole resonator this file
/// uses, for angular frequency `w` and pole radius `r`. Multiply a unit-variance
/// drive by this and the mode settles at unit amplitude, whatever its frequency
/// and decay.
///
/// For `H(z) = 1 / (1 - 2r cos(w) z^-1 + r^2 z^-2)` the output/input *variance*
/// ratio is
///
/// ```text
///     (1 + r^2) / [ (1 - r^2) ((1 + r^2)^2 - 4 r^2 cos^2 w) ]
/// ```
///
/// The trailing factor is expanded as `(1 + r^2 - 2r cos w)(1 + r^2 + 2r cos w)`
/// and each half rewritten around `sin(w/2)`, because evaluating it as written
/// loses every significant bit to cancellation when `w` is small and `r` is near
/// 1 — precisely the case that matters here.
///
/// The frequency term dominates and cannot be dropped: a decay-only estimate
/// such as `sqrt(2(1-r))` is short by roughly `1/(2 sin w)`, which is 120x for a
/// 60 Hz mode at 48 kHz and pins the whole bank against the output clipper.
#[inline]
fn noise_norm(w: f32, r: f32) -> f32 {
    let hs = (0.5 * w).sin();
    let lo = (1.0 - r) * (1.0 - r) + 4.0 * r * hs * hs;
    let hi = ((1.0 + r) * (1.0 + r) - 4.0 * r * hs * hs).max(1e-12);
    ((1.0 - r) * (1.0 + r) * lo * hi / (1.0 + r * r))
        .max(1e-30)
        .sqrt()
}

/// Contact-time lowpass. A striker in contact for `tau` seconds delivers a
/// roughly half-sine force pulse whose spectrum rolls off beyond
/// `fc ~ 1/(pi tau)`. A hard hit is a short contact and a bright spectrum, so
/// velocity changes the timbre and not merely the level.
#[inline]
fn excite(freq: f32, fc: f32) -> f32 {
    let r = freq / fc.max(30.0);
    let d = 1.0 + r * r;
    1.0 / (d * d)
}

/// `J_0` to within a few percent — enough to weight the axisymmetric membrane
/// modes by the mode shape at the strike radius, and only ever evaluated at
/// note_on. Series below x = 3, leading asymptotic term above.
fn bessel_j0(x: f32) -> f32 {
    let x = x.abs();
    if x < 3.0 {
        let t = x * x;
        let t2 = t * t;
        1.0 - t / 4.0 + t2 / 64.0 - t2 * t / 2304.0 + t2 * t2 / 147_456.0
    } else {
        (2.0 / (PI * x)).sqrt() * (x - PI / 4.0).cos()
    }
}

/// Saturator with a hard input clamp: bounded to +/-1.333 for any finite input,
/// and near-linear where the signal actually lives.
#[inline]
fn soft_clip(x: f32) -> f32 {
    let y = x.clamp(-2.0, 2.0);
    y - y * y * y * (1.0 / 12.0)
}

/// Relative partial levels of an opera gong. The fundamental dominates — that is
/// why you can hear the glide as a *pitch* moving rather than as a timbre shift.
const OPERA_AMP: [f32; 6] = [1.0, 0.45, 0.30, 0.22, 0.15, 0.10];

// ---------------------------------------------------------------------------
// note_on: build the instrument
// ---------------------------------------------------------------------------

impl WorldPercVoice {
    /// Trigger a hit. Fully re-initialises state, so a stolen voice never carries
    /// the previous note's ring across.
    pub fn note_on(&mut self, freq_hz: f32, velocity: f32, p: &WorldPercParams, rng: &mut Rng) {
        self.reset();
        let kind = p.kind;
        self.kind = kind;
        // Reseed the render-thread noise source so repeated hits differ even
        // when every parameter is identical.
        self.rng = Rng::new(rng.next_u64() ^ 0x9E37_79B9_7F4A_7C15);

        let vel = ctl(velocity, 1.0, 0.02, 1.0);
        let hum = ctl(p.humanize, 0.6, 0.0, 1.0);
        let dec = ctl(p.decay, 1.0, 0.1, 4.0);
        let bright = ctl(p.brightness, 0.5, 0.0, 1.0);
        let art = ctl(p.articulation, 0.0, 0.0, 1.0);
        let dens = ctl(p.density, 1.0, 0.1, 4.0);
        let bend = ctl(p.pitch_bend, 1.0, -3.0, 3.0);
        let bloom = ctl(p.bloom, 1.0, 0.0, 2.0);
        let nz = ctl(p.noise, 1.0, 0.0, 2.0);

        let key = (ctl(freq_hz, KEY_REF_HZ, 8.0, 24_000.0) / KEY_REF_HZ).powf(ctl(
            p.key_track,
            1.0,
            0.0,
            1.0,
        ));
        // Per-hit gross detune: no two strikes of a real object are identical.
        let hit_detune = 1.0 + 0.010 * hum * rng.bipolar();
        // The rattles spread modes up to ~4x the base, so the base itself is held
        // well below Nyquist and the spread is trimmed by add_partial.
        let base = (kind.nominal_hz()
            * key
            * semitones_to_ratio(ctl(p.tune, 0.0, -36.0, 36.0))
            * hit_detune)
            .clamp(10.0, self.sr * 0.16);
        // Contact time: harder and faster hits shorten it and so brighten the
        // excitation spectrum.
        let fc = kind.strike_fc()
            * (0.5 + 1.4 * bright)
            * (0.55 + 0.7 * vel)
            * (1.0 + 0.30 * hum * rng.bipolar());
        // Per-hit strike-position jitter — the dominant source of hit-to-hit
        // variation on anything with a head.
        let jpos = 0.13 * hum * rng.bipolar();
        // Per-partial micro-detune.
        let det = 0.006 * hum;
        let lvl = (0.35 + 0.65 * vel) * (1.0 + 0.16 * hum * rng.bipolar());

        self.modal_gain = 1.0;
        self.noise_gain = 0.6;
        self.drive_lp
            .set_cutoff((self.sr * 0.3).min(4000.0), self.sr);

        match kind {
            // --- shaken and scraped rattles: stochastic grain clouds ---------
            WorldPercKind::Cabasa => {
                // A steel ball chain dragged across a ridged steel cylinder.
                // Every ridge crossing is one collision: well over a thousand a
                // second, each a few-millisecond metallic ping. Dry and bright.
                self.grain_lo = 0;
                for i in 0..10 {
                    let f =
                        base * 0.48 * (3.9f32).powf(i as f32 / 9.0) * (1.0 + 0.12 * rng.bipolar());
                    self.add_partial(f, rng.range(0.004, 0.018) * dec, 1.0, 0.0);
                }
                self.grain_hi = self.n_partials;
                self.arm_cloud(
                    1800.0 * dens,
                    450.0 * dens,
                    0.13 * dec,
                    0.95,
                    0.40,
                    0.5,
                    false,
                );
                self.add_band(base * 1.05, 1.0, 0.55 * nz, 0.0006, 0.05 * dec, 0.0);
                self.noise_gain = 0.55;
            }
            WorldPercKind::Caxixi => {
                // A closed wicker basket of seeds. Shaken forward, the seeds hit
                // the flat gourd base together — a hard woody slap the cabasa has
                // no equivalent of — then rattle against the weave.
                self.add_partial(base * 0.11, 0.055 * dec, 0.9, 0.0);
                self.add_partial(base * 0.19, 0.035 * dec, 0.6, 0.0);
                self.add_partial(base * 0.34, 0.022 * dec, 0.4, 0.0);
                self.grain_lo = self.n_partials;
                for i in 0..9 {
                    let f =
                        base * 0.5 * (4.8f32).powf(i as f32 / 8.0) * (1.0 + 0.14 * rng.bipolar());
                    self.add_partial(f, rng.range(0.008, 0.030) * dec, 0.55, 0.0);
                }
                self.grain_hi = self.n_partials;
                self.arm_cloud(
                    850.0 * dens,
                    260.0 * dens,
                    0.16 * dec,
                    0.80,
                    0.45,
                    0.35,
                    false,
                );
                self.add_band(base * 0.16, 0.9, 0.7 * nz, 0.0008, 0.045 * dec, 0.0);
                self.set_body(&[BodyPeak {
                    freq: 430.0,
                    q: 1.1,
                    gain_db: 5.0,
                }]);
                self.noise_gain = 0.5;
            }
            WorldPercKind::Maracas => {
                // Seeds slam into the far wall of the shell, fall back, and hit
                // the near wall again: a real maraca stroke is two bursts about
                // 70 ms apart, and single-burst maracas never sound right.
                self.grain_lo = 0;
                for i in 0..9 {
                    let f =
                        base * 0.55 * (3.1f32).powf(i as f32 / 8.0) * (1.0 + 0.13 * rng.bipolar());
                    self.add_partial(f, rng.range(0.004, 0.014) * dec, 1.0, 0.0);
                }
                self.grain_hi = self.n_partials;
                self.arm_cloud(
                    1500.0 * dens,
                    300.0 * dens,
                    0.075 * dec,
                    0.95,
                    0.45,
                    0.45,
                    false,
                );
                self.arm_restrike(1, 0.055 + 0.030 * (1.0 - art), 0.0, 0.62, 0.6, 0.30);
                self.add_band(base * 0.9, 0.9, 0.5 * nz, 0.0005, 0.04 * dec, 0.0);
                self.set_body(&[
                    BodyPeak {
                        freq: 700.0,
                        q: 1.0,
                        gain_db: 4.0,
                    },
                    BodyPeak {
                        freq: 1700.0,
                        q: 0.9,
                        gain_db: 3.0,
                    },
                ]);
                self.noise_gain = 0.5;
            }
            WorldPercKind::SleighBells => {
                // A strap of small closed sphere bells. A shake is not a spray of
                // noise: it is a few dozen *individual* bells struck per second,
                // each ringing a few hundred milliseconds with an audible pitch,
                // and the graded sizes on a strap make that a chord rather than a
                // band. Drive the cloud at bell-strike rates, not at seed-rattle
                // rates, or the pitch smears into the same hiss as a maraca.
                self.grain_lo = 0;
                for i in 0..8 {
                    let f0 = base * (0.55 + 0.80 * i as f32 / 7.0) * (1.0 + 0.06 * rng.bipolar());
                    for (j, &r) in SMALL_BELL.iter().take(3).enumerate() {
                        let t = (0.62 - 0.13 * j as f32) * dec * rng.range(0.8, 1.2);
                        self.add_partial(
                            f0 * r * (1.0 + det * rng.bipolar()),
                            t,
                            1.0 / (1.0 + j as f32),
                            0.0,
                        );
                    }
                }
                self.grain_hi = self.n_partials;
                self.arm_cloud(
                    150.0 * dens,
                    30.0 * dens,
                    0.30 * dec,
                    0.55,
                    0.55,
                    0.15,
                    false,
                );
                self.add_band(base * 2.2, 1.0, 0.25 * nz, 0.0008, 0.06 * dec, 0.0);
                self.noise_gain = 0.3;
            }
            WorldPercKind::RainStick => {
                // Hundreds of seeds cascading past internal thorns. The density
                // rises as the cascade gets going and thins as the tube empties,
                // over several seconds — a shaped cloud, not a decaying one.
                self.grain_lo = 0;
                for i in 0..10 {
                    let f =
                        base * 0.45 * (4.4f32).powf(i as f32 / 9.0) * (1.0 + 0.15 * rng.bipolar());
                    self.add_partial(f, rng.range(0.004, 0.020) * dec, 1.0, 0.0);
                }
                self.grain_hi = self.n_partials;
                self.arm_cloud(1400.0 * dens, 60.0 * dens, 3.4 * dec, 0.80, 0.70, 0.4, true);
                self.add_band(base * 0.35, 1.0, 0.30 * nz, 0.010, 2.5 * dec, 0.0);
                self.set_body(&[
                    BodyPeak {
                        freq: 210.0,
                        q: 1.4,
                        gain_db: 6.0,
                    },
                    BodyPeak {
                        freq: 430.0,
                        q: 1.2,
                        gain_db: 4.0,
                    },
                ]);
                self.noise_gain = 0.4;
            }
            WorldPercKind::OceanDrum => {
                // Steel beads rolling between two heads. Far slower and lower
                // than a rattle: the heads themselves resonate under the wash.
                self.grain_lo = 0;
                for i in 0..10 {
                    let f =
                        base * 0.40 * (5.0f32).powf(i as f32 / 9.0) * (1.0 + 0.15 * rng.bipolar());
                    self.add_partial(f, rng.range(0.010, 0.055) * dec, 1.0, 0.0);
                }
                self.grain_hi = self.n_partials;
                self.arm_cloud(1200.0 * dens, 80.0 * dens, 3.0 * dec, 0.70, 0.75, 0.5, true);
                self.add_band(base * 0.25, 0.8, 0.55 * nz, 0.020, 2.4 * dec, 0.0);
                self.set_body(&[
                    BodyPeak {
                        freq: 120.0,
                        q: 1.0,
                        gain_db: 7.0,
                    },
                    BodyPeak {
                        freq: 260.0,
                        q: 1.2,
                        gain_db: 4.0,
                    },
                ]);
                self.noise_gain = 0.5;
            }
            WorldPercKind::Vibraslap => {
                // A wooden ball struck against the palm shakes loose metal pins
                // inside a hollow wooden box. The pins keep bouncing for a second
                // or more: a chaotic buzz far longer than the initial crack.
                self.add_partial(base * 0.16, 0.09 * dec, 0.7, 0.0);
                self.add_partial(base * 0.27, 0.05 * dec, 0.4, 0.0);
                self.grain_lo = self.n_partials;
                let (_, hi) = self.dense(
                    base * 0.55,
                    base * 3.1,
                    16,
                    0.50 * dec,
                    0.16 * dec,
                    1.5,
                    0.0,
                    rng,
                );
                self.grain_hi = hi;
                self.arm_cloud(
                    700.0 * dens,
                    45.0 * dens,
                    1.9 * dec,
                    0.75,
                    0.60,
                    0.25,
                    false,
                );
                self.add_band(base * 0.4, 1.2, 0.5 * nz, 0.0008, 0.06 * dec, 0.0);
                self.set_body(&[
                    BodyPeak {
                        freq: 380.0,
                        q: 1.2,
                        gain_db: 6.0,
                    },
                    BodyPeak {
                        freq: 1500.0,
                        q: 0.9,
                        gain_db: 3.0,
                    },
                ]);
                self.noise_gain = 0.4;
            }

            // --- struck wood and metal idiophones ---------------------------
            WorldPercKind::Castanets => {
                // Two hardwood shells cracking together: a hard 1-3 kHz wooden
                // cluster over in a twentieth of a second. Castanets are almost
                // never single strokes, so a flam is the floor and articulation
                // opens it out into a roll.
                self.ratio_bank(
                    base,
                    &CASTANET,
                    fc,
                    0.055 * dec,
                    0.55,
                    1.0,
                    det + 0.004,
                    0.35 * hum,
                    rng,
                );
                self.add_band(base * 2.2, 0.8, 0.85 * nz, 0.00025, 0.012 * dec, 0.0);
                let strokes = 1 + (art * 4.0) as u32;
                self.arm_restrike(strokes, 0.030 + 0.030 * (1.0 - art), 0.85, 0.0, 0.82, 0.35);
                self.noise_gain = 0.7;
            }
            WorldPercKind::TempleBlocks => {
                // Hollow carved shells. The slot couples the two walls, so the
                // pitch is clear even though the knock is over in a tenth of a
                // second. The cavity is the instrument, so it tracks the size.
                self.ratio_bank(
                    base,
                    &TEMPLE,
                    fc,
                    0.16 * dec,
                    0.75,
                    1.0,
                    det + 0.003,
                    0.35 * hum,
                    rng,
                );
                self.add_band(base * 3.2, 0.9, 0.5 * nz, 0.0004, 0.012 * dec, 0.0);
                self.set_body(&[BodyPeak {
                    freq: base * 1.35,
                    q: 2.0,
                    gain_db: 5.0,
                }]);
                self.noise_gain = 0.55;
            }
            WorldPercKind::WoodFish => {
                // Muyu: a thick-walled hollow wooden fish. Low, dull and heavily
                // damped — almost all of the energy is gone in 100 ms.
                self.ratio_bank(
                    base,
                    &WOODFISH_MODES,
                    fc * 0.7,
                    0.10 * dec,
                    0.9,
                    1.0,
                    det + 0.010,
                    0.60 * hum,
                    rng,
                );
                self.add_band(base * 2.4, 0.8, 0.55 * nz, 0.0008, 0.018 * dec, 0.0);
                self.set_body(&[
                    BodyPeak {
                        freq: base * 1.9,
                        q: 1.6,
                        gain_db: 6.0,
                    },
                    BodyPeak {
                        freq: base * 5.0,
                        q: 1.0,
                        gain_db: -6.0,
                    },
                ]);
                self.noise_gain = 0.6;
            }
            WorldPercKind::Anvil => {
                // A struck steel block: hard, bright, and ringing for over a
                // second, with a metallic spray of contact noise at the onset.
                self.ratio_bank(
                    base,
                    &ANVIL_MODES,
                    fc,
                    1.4 * dec,
                    0.45,
                    1.0,
                    det + 0.002,
                    0.30 * hum,
                    rng,
                );
                self.add_band(base * 5.5, 1.2, 0.7 * nz, 0.0002, 0.02 * dec, 0.0);
                self.noise_gain = 0.5;
            }
            WorldPercKind::FingerCymbals => {
                // Two thick bronze discs (tingsha / zills). Almost undamped, so
                // they ring for seconds — and the pair is never perfectly
                // matched, so the slow beating between them is the signature.
                let beat = 1.0 + (1.6 + 1.4 * rng.next_f32()) / base.max(50.0);
                for &r in TINGSHA.iter() {
                    let f = base * r * (1.0 + det * rng.bipolar());
                    let t = 3.2 * dec * r.powf(-0.6);
                    let a = excite(f, fc);
                    self.add_partial(f, t, a, 0.0);
                    self.add_partial(f * beat, t, a * 0.85, 0.0);
                }
                self.add_band(base * 2.6, 1.4, 0.25 * nz, 0.0003, 0.02 * dec, 0.0);
                self.noise_gain = 0.4;
            }
            WorldPercKind::BellTree => {
                // A rack of graded bells swept with a rod. What you hear is a
                // glissando: each bell enters a few milliseconds after the one
                // below it. Articulation reverses the sweep direction.
                let up = art < 0.5;
                let sweep = (0.34 / dens).clamp(0.05, 1.2);
                for i in 0..18 {
                    let u = i as f32 / 17.0;
                    let f0 = base * 0.55 * (6.0f32).powf(u) * (1.0 + 0.03 * rng.bipolar());
                    let d = (if up { u } else { 1.0 - u }) * sweep + 0.004 * rng.next_f32();
                    let t = 0.55 * dec * rng.range(0.7, 1.3);
                    self.add_partial(f0, t, 1.0, d);
                    self.add_partial(f0 * 1.62 * (1.0 + det * rng.bipolar()), t * 0.6, 0.5, d);
                }
                self.add_band(base * 3.0, 1.0, 0.20 * nz, 0.002, 0.15 * dec, 0.0);
                // Only two or three bells sound at any instant, so the
                // normalised bank needs far more gain than a struck object
                // whose modes all fire together.
                self.modal_gain = 4.5;
                self.noise_gain = 1.2;
            }

            // --- membranes ---------------------------------------------------
            WorldPercKind::Darbuka => {
                // Goblet drum. A palm near the centre is the ringing doum; a
                // fingertip on the rim is the tek, short and bright, with the
                // ceramic or spun-aluminium shell cracking underneath it.
                let pos = (0.16 + 0.72 * art + jpos).clamp(0.05, 0.95);
                self.membrane(
                    base,
                    pos,
                    fc * (1.0 + 1.2 * art),
                    (0.42 - 0.28 * art) * dec,
                    0.85,
                    1.0,
                    hum,
                    rng,
                );
                self.add_band(
                    base * (4.0 + 6.0 * art),
                    1.1,
                    (0.35 + 0.55 * art) * nz,
                    0.0004,
                    (0.03 + 0.02 * art) * dec,
                    0.0,
                );
                self.set_body(&[
                    BodyPeak {
                        freq: 410.0,
                        q: 1.1,
                        gain_db: 4.0,
                    },
                    BodyPeak {
                        freq: 1250.0,
                        q: 0.9,
                        gain_db: 3.0,
                    },
                ]);
                self.set_bend(1.4 * bend * (1.0 - 0.5 * art), 0.0, 0.020);
            }
            WorldPercKind::Riq => {
                // A small, very high-tuned fish-skin frame drum set in a ring of
                // brass jingle pairs. Articulation moves from a struck head to a
                // pure jingle shake.
                let pos = (0.20 + 0.70 * art + jpos).clamp(0.05, 0.95);
                // The head is tiny and stretched hard, so it barely rings; what
                // carries a riq is the ring of brass jingles, and they sound on
                // every stroke rather than only on a shake.
                self.membrane(
                    base,
                    pos,
                    fc,
                    (0.20 - 0.11 * art) * dec,
                    0.9,
                    0.55,
                    hum,
                    rng,
                );
                self.grain_lo = self.n_partials;
                let (_, hi) = self.dense(
                    base * 6.0,
                    base * 22.0,
                    12,
                    0.85 * dec,
                    0.28 * dec,
                    1.8 + 0.9 * art,
                    0.004,
                    rng,
                );
                self.grain_hi = hi;
                self.arm_cloud(
                    420.0 * dens,
                    60.0 * dens,
                    (0.16 + 0.35 * art) * dec,
                    0.45 + 0.35 * art,
                    0.55,
                    0.20,
                    false,
                );
                self.add_band(base * 3.0, 1.0, 0.4 * nz, 0.0005, 0.02 * dec, 0.0);
                self.set_bend(1.0 * bend, 0.0, 0.018);
            }
            WorldPercKind::FrameDrum => {
                // A large shallow hand drum (bodhran, daf, tar): a deep open tone
                // from the centre, a dry wooden slap at the rim.
                let pos = (0.12 + 0.80 * art + jpos).clamp(0.05, 0.95);
                self.membrane(
                    base,
                    pos,
                    fc * (1.0 + 1.4 * art),
                    (0.55 - 0.35 * art) * dec,
                    0.80,
                    1.0,
                    hum,
                    rng,
                );
                self.add_band(
                    base * (6.0 + 10.0 * art),
                    0.9,
                    (0.30 + 0.60 * art) * nz,
                    0.0006,
                    (0.05 + 0.02 * art) * dec,
                    0.0,
                );
                self.set_body(&[
                    BodyPeak {
                        freq: 190.0,
                        q: 0.9,
                        gain_db: 5.0,
                    },
                    BodyPeak {
                        freq: 520.0,
                        q: 0.8,
                        gain_db: -3.0,
                    },
                ]);
                self.set_bend(1.6 * bend, 0.0, 0.030);
            }
            WorldPercKind::TalkingDrum => {
                // Hourglass drum. Squeezing the tension cords under the arm
                // stretches the head *while it rings*, so the pitch slides up by
                // several semitones; releasing slides it back down. That glide is
                // the entire point of the instrument, so it is a real envelope
                // here and not an afterthought.
                let pos = (0.30 + 0.35 * art + jpos).clamp(0.05, 0.95);
                self.membrane(base, pos, fc, 0.50 * dec, 0.85, 1.0, hum, rng);
                self.add_band(base * 8.0, 1.0, 0.35 * nz, 0.0006, 0.03 * dec, 0.0);
                self.set_body(&[BodyPeak {
                    freq: 250.0,
                    q: 1.0,
                    gain_db: 4.0,
                }]);
                // Seven semitones is about the range of a good player.
                self.set_bend(0.0, 7.0 * bend * (1.0 - 2.0 * art), 0.12);
            }
            WorldPercKind::Udu => {
                // A clay pot with a side hole. Slapping the hole pops the
                // Helmholtz resonance of the enclosed air — a deep hollow boom no
                // membrane produces — while the clay wall gives a dry high slap.
                let helm = base * (1.0 - 0.35 * art);
                self.add_partial(helm, (0.45 - 0.20 * art) * dec, 1.6, 0.0);
                self.add_partial(
                    helm * 2.0 * (1.0 + det * rng.bipolar()),
                    0.12 * dec,
                    0.25,
                    0.0,
                );
                // The pot wall is a stiff shell, not a head: sparse and fast.
                self.ratio_bank(
                    base * 4.6,
                    &[1.0, 1.62, 2.31, 3.4, 4.7],
                    fc,
                    (0.10 + 0.10 * art) * dec,
                    1.1,
                    0.45 + 0.5 * art,
                    det + 0.005,
                    0.35 * hum,
                    rng,
                );
                self.add_band(
                    base * 9.0,
                    0.9,
                    (0.30 + 0.5 * art) * nz,
                    0.0006,
                    0.03 * dec,
                    0.0,
                );
                self.set_body(&[BodyPeak {
                    freq: helm,
                    q: 3.5,
                    gain_db: 8.0,
                }]);
                self.set_bend(0.9 * bend, 0.0, 0.035);
            }
            WorldPercKind::Surdo => {
                // The big Brazilian bass drum. Long, deep, and it drops pitch
                // hard: the head is stretched most at the instant of impact.
                // Articulation is the hand staying on the head to muffle it.
                let pos = (0.12 + 0.25 * art + jpos * 0.6).clamp(0.05, 0.95);
                self.membrane(
                    base,
                    pos,
                    fc,
                    (1.25 - 0.90 * art) * dec,
                    0.75,
                    1.0,
                    hum,
                    rng,
                );
                self.add_band(base * 10.0, 0.8, 0.30 * nz, 0.001, 0.04 * dec, 0.0);
                self.set_body(&[
                    BodyPeak {
                        freq: 78.0,
                        q: 1.0,
                        gain_db: 6.0,
                    },
                    BodyPeak {
                        freq: 2200.0,
                        q: 0.7,
                        gain_db: -8.0,
                    },
                ]);
                self.set_bend(2.6 * bend, 0.0, 0.045);
            }
            WorldPercKind::Timbale => {
                // Metal shell, one high-tuned head, played with sticks. The rim
                // shot cracks against the steel, which rings well above the head.
                let pos = (0.35 + 0.55 * art + jpos).clamp(0.05, 0.95);
                self.membrane(
                    base,
                    pos,
                    fc * (1.0 + 1.5 * art),
                    (0.30 - 0.14 * art) * dec,
                    0.95,
                    1.0,
                    hum,
                    rng,
                );
                self.ratio_bank(
                    base * 7.5,
                    &[1.0, 1.53, 2.24, 3.1],
                    fc * 2.0,
                    (0.25 + 0.35 * art) * dec,
                    0.6,
                    0.30 + 0.5 * art,
                    0.010,
                    0.30 * hum,
                    rng,
                );
                self.add_band(
                    base * 12.0,
                    1.0,
                    (0.35 + 0.70 * art) * nz,
                    0.00025,
                    (0.02 + 0.02 * art) * dec,
                    0.0,
                );
                self.set_bend(1.1 * bend, 0.0, 0.018);
            }
            WorldPercKind::Cuica => {
                // Friction drum. A thin stick fixed to the underside of the head
                // is rubbed with a wet cloth: stick-slip drives the head
                // continuously, while the other hand presses the head to change
                // its tension. The result glides and warbles like a voice, so it
                // is built as a *driven* resonance with formants rather than as a
                // struck one.
                self.drive_lp
                    .set_cutoff((self.sr * 0.3).min(900.0), self.sr);
                let pos = (0.22 + jpos * 0.4).clamp(0.05, 0.9);
                for &(m, ratio) in MEMBRANE.iter().take(6) {
                    let f = base * ratio * (1.0 + det * rng.bipolar());
                    let shape = if m == 0 {
                        bessel_j0(ratio * J01 * pos).abs()
                    } else {
                        pos.powf(m as f32 * 0.7)
                    };
                    let t = 0.10 * dec * ratio.powf(-0.6);
                    self.add_driven(f, t, shape * excite(f, fc), 0.0, 0.35, 1.0, 0.30 * dec);
                }
                self.add_band(base * 3.0, 1.2, 0.18 * nz, 0.004, 0.20 * dec, 0.0);
                // Vowel-like formants are what make a cuica read as a voice.
                self.set_body(&[
                    BodyPeak {
                        freq: 620.0,
                        q: 2.4,
                        gain_db: 9.0,
                    },
                    BodyPeak {
                        freq: 1180.0,
                        q: 2.8,
                        gain_db: 7.0,
                    },
                    BodyPeak {
                        freq: 2650.0,
                        q: 2.0,
                        gain_db: 4.0,
                    },
                ]);
                let dir = 1.0 - 2.0 * art;
                self.wob_depth = 0.55;
                self.wob_inc = 2.0 * PI * 5.5 * CTL_DIV as f32 / self.sr;
                self.set_bend(-4.5 * bend * dir, 2.5 * bend * dir, 0.09);
                self.noise_gain = 0.35;
            }
            WorldPercKind::Berimbau => {
                // A steel string on a wooden bow with a gourd resonator, struck
                // with a thin stick. Pressing a coin against the string raises
                // the pitch about a whole tone — the two-note berimbau language.
                let f0 = base * semitones_to_ratio(2.0 * art);
                for i in 1..=14 {
                    let n = i as f32;
                    // Stiff steel stretches the upper partials slightly sharp.
                    let f = f0 * n * (1.0 + 2.6e-4 * n * n).sqrt() * (1.0 + det * rng.bipolar());
                    let t = (1.6 - 0.5 * art) * dec / (1.0 + 0.55 * (n - 1.0));
                    self.add_partial(f, t, excite(f, fc) / n.powf(0.7), 0.0);
                }
                self.add_band(f0 * 9.0, 1.0, 0.35 * nz, 0.0003, 0.016 * dec, 0.0);
                self.set_body(&[
                    BodyPeak {
                        freq: 330.0,
                        q: 2.2,
                        gain_db: 8.0,
                    },
                    BodyPeak {
                        freq: 900.0,
                        q: 1.4,
                        gain_db: 3.0,
                    },
                ]);
                self.noise_gain = 0.45;
            }

            // --- Chinese gongs ------------------------------------------------
            WorldPercKind::ChauGong => {
                // Tam-tam. Hundreds of modes and no definite pitch — but the
                // plate is thin enough that the vibration is nonlinear, so energy
                // pumps *upward* out of the low modes into the high ones for a
                // second or two after the strike. It swells before it fades, and
                // that is modelled here as a delayed, ramped drive on every
                // partial above ~7x the fundamental rather than an impulse.
                self.drive_lp
                    .set_cutoff((self.sr * 0.3).min(12000.0), self.sr);
                self.gong_bloom(
                    base * 0.85,
                    (base * 190.0).min(self.sr * 0.42),
                    42,
                    base * 7.0,
                    1.5 * bloom.max(0.05),
                    7.0 * dec,
                    1.6 * dec,
                    1.0,
                    3.6 * bloom,
                    rng,
                );
                self.add_band(base * 30.0, 0.7, 0.20 * nz, 0.004, 1.2 * dec, 0.02);
                self.set_bend(0.0, -0.8 * bend, 0.9);
                self.modal_gain = 1.6;
                self.noise_gain = 0.35;
            }
            WorldPercKind::WindGong => {
                // A thin flat unlathed disc. The same nonlinear bloom as a
                // tam-tam, but faster, brighter and far shorter-lived.
                self.drive_lp
                    .set_cutoff((self.sr * 0.3).min(13000.0), self.sr);
                self.gong_bloom(
                    base * 0.9,
                    (base * 120.0).min(self.sr * 0.42),
                    34,
                    base * 4.0,
                    0.55 * bloom.max(0.05),
                    3.2 * dec,
                    0.9 * dec,
                    1.0,
                    2.9 * bloom,
                    rng,
                );
                self.add_band(base * 40.0, 0.7, 0.22 * nz, 0.002, 0.7 * dec, 0.01);
                self.modal_gain = 1.6;
                self.noise_gain = 0.35;
            }
            WorldPercKind::OperaGongHigh => {
                // 小锣 xiao luo. Hammered slightly convex, so as the amplitude
                // decays the effective stiffness RISES and the pitch glides UP,
                // typically by a major second to a fourth over a few hundred
                // milliseconds. Together with its falling partner this is the
                // most identifying feature of Chinese opera percussion.
                for (i, &r) in OPERA.iter().enumerate() {
                    let f = base * r * (1.0 + (det + 0.002) * rng.bipolar());
                    self.add_partial(
                        f,
                        0.65 * dec * r.powf(-0.55),
                        OPERA_AMP[i] * excite(f, fc),
                        0.0,
                    );
                }
                self.dense(
                    base * 6.5,
                    (base * 16.0).min(self.sr * 0.42),
                    6,
                    0.25 * dec,
                    0.10 * dec,
                    0.22,
                    0.006,
                    rng,
                );
                self.add_band(base * 3.0, 1.1, 0.30 * nz, 0.0004, 0.05 * dec, 0.0);
                self.set_bend(0.0, 4.0 * bend, 0.22);
                self.noise_gain = 0.4;
            }
            WorldPercKind::OperaGongLow => {
                // 大锣 da luo. Hammered concave, so the pitch glides DOWN after
                // the strike — the exact opposite of the high gong.
                for (i, &r) in OPERA.iter().enumerate() {
                    let f = base * r * (1.0 + (det + 0.002) * rng.bipolar());
                    self.add_partial(
                        f,
                        1.25 * dec * r.powf(-0.55),
                        OPERA_AMP[i] * excite(f, fc),
                        0.0,
                    );
                }
                self.dense(
                    base * 6.0,
                    (base * 18.0).min(self.sr * 0.42),
                    8,
                    0.45 * dec,
                    0.16 * dec,
                    0.28,
                    0.008,
                    rng,
                );
                self.add_band(base * 2.6, 1.0, 0.28 * nz, 0.0006, 0.07 * dec, 0.0);
                self.set_bend(0.0, -5.0 * bend, 0.26);
                self.noise_gain = 0.4;
            }
            WorldPercKind::NippleGong => {
                // The raised central boss mass-loads the centre and pulls the
                // modes into a near-harmonic series, so unlike every other gong
                // here it has a clear, singable pitch and a long steady ring.
                self.ratio_bank(
                    base,
                    &NIPPLE,
                    fc,
                    4.0 * dec,
                    0.50,
                    1.0,
                    det + 0.0015,
                    0.25 * hum,
                    rng,
                );
                self.dense(
                    base * 10.0,
                    (base * 26.0).min(self.sr * 0.42),
                    6,
                    0.60 * dec,
                    0.25 * dec,
                    0.12,
                    0.010,
                    rng,
                );
                self.add_band(base * 4.0, 1.2, 0.20 * nz, 0.0005, 0.06 * dec, 0.0);
                self.set_bend(0.0, -0.5 * bend, 0.5);
                self.noise_gain = 0.35;
            }
        }

        // A pathological tuning could push every mode past Nyquist; never let a
        // voice come out completely empty.
        if self.n_partials == 0 && self.n_bands == 0 {
            self.add_partial(base.clamp(20.0, self.sr * 0.4), 0.15, 1.0, 0.0);
        }
        self.normalize();

        self.gain = lvl.clamp(0.05, 2.0);
        // Lifetime: a voice may not be declared dead before its last scheduled
        // onset has actually happened (bell-tree glissando, gong bloom).
        let mut onset = 0u32;
        for q in self.partials[..self.n_partials].iter() {
            onset = onset.max(q.delay.saturating_add(q.drive_left));
        }
        onset = onset.max(self.cloud_left);
        onset = onset.max(
            self.restrike_left
                .saturating_mul(self.restrike_period as u32),
        );
        self.min_life = onset.saturating_add((0.05 * self.sr) as u32);
        self.max_life = ((self.tail_s + 0.3).clamp(0.05, 15.0) * self.sr) as u32;
        // Ramp out over the last 40 ms of the hard cap so a tail that is still
        // sounding when the cap arrives fades instead of being cut.
        let fade = ((0.04 * self.sr) as u32).max(64);
        self.fade_at = self.max_life.saturating_sub(fade);
        self.fade_k = (-6.9078 / fade as f32).exp();
        self.quiet_limit = (0.03 * self.sr) as u32;
        self.age = 0;
        self.quiet = 0;
        self.choke = 1.0;
        self.choking = false;
        self.active = true;
    }
}

// ---------------------------------------------------------------------------
// Realtime path. No allocation, no locks, no panics below this line.
// ---------------------------------------------------------------------------

impl WorldPercVoice {
    /// Move a slice of the bank onto the current pitch-envelope offset. Only a
    /// chunk is retuned per control tick, which bounds the worst case for a
    /// 48-mode gong to well under one transcendental per sample.
    fn retune_range(&mut self, start: usize, end: usize) {
        let shift = (self.bend_a * self.bend_env
            + self.bend_b * (1.0 - self.bend_env)
            + self.wob_depth * self.wob_phase.sin())
        .clamp(-24.0, 24.0);
        // ⚠ The producer's wheel multiplies the engine's own glide rather
        // than replacing it: a cuica bent by hand while the thumb slides
        // should do both.
        let ratio = semitones_to_ratio(shift) * self.wheel_bend;
        let sr = self.sr;
        for q in self.partials[start..end.min(self.n_partials)].iter_mut() {
            let f = q.freq * ratio;
            // A mode bent past Nyquist keeps its old coefficients rather than
            // being folded to a wrong frequency.
            if f > 5.0 && f < sr * 0.47 {
                q.mode.set(f, q.t60, sr);
                if q.drive > 0.0 {
                    // The drive normalisation is frequency dependent, so a glide
                    // has to carry it along. Left fixed, a cuica pressed down a
                    // fifth gained 3x in level for no reason but the resonator's
                    // rising noise gain — loudest at the *bottom* of the sweep,
                    // which is backwards for a friction drum as well as being
                    // straight into the clipper.
                    q.drive_scale = noise_norm(2.0 * PI * f / sr, q.pole_r);
                }
            }
        }
    }

    fn retune_all(&mut self) {
        self.retune_range(0, self.n_partials);
        self.retune_cursor = 0;
    }

    pub fn render(&mut self, p: &WorldPercParams) -> f32 {
        if !self.active {
            return 0.0;
        }

        // The hard lifetime cap must not chop a still-ringing tail. Reuse the
        // release ramp so the voice always ends at silence.
        if !self.choking && self.age >= self.fade_at {
            self.choking = true;
            self.choke_k = self.fade_k;
        }

        // --- pitch glide -----------------------------------------------------
        if self.bend_active {
            self.bend_env *= self.bend_k;
            self.ctl += 1;
            if self.ctl >= CTL_DIV {
                self.ctl = 0;
                self.wob_phase += self.wob_inc;
                if self.wob_phase > 2.0 * PI {
                    self.wob_phase -= 2.0 * PI;
                }
                let s = self.retune_cursor;
                let e = (s + RETUNE_CHUNK).min(self.n_partials);
                self.retune_range(s, e);
                self.retune_cursor = if e >= self.n_partials { 0 } else { e };
                // Settled, and the whole bank has seen the final offset.
                if self.bend_env < 0.01 && self.retune_cursor == 0 && self.wob_depth <= 0.0 {
                    self.bend_env = 0.0;
                    self.bend_active = false;
                    self.retune_all();
                }
            }
        }

        // --- repeat strokes (castanet roll, maraca double hit) ---------------
        if self.restrike_left > 0 {
            self.restrike_timer = self.restrike_timer.saturating_sub(1);
            if self.restrike_timer == 0 {
                self.restrike_left -= 1;
                if self.rs_modal > 0.0 {
                    for i in 0..self.n_partials {
                        let v = self.rs_modal * self.rng.range(0.7, 1.0);
                        let q = &mut self.partials[i];
                        q.inject += v * q.weight * q.inj_scale;
                    }
                    self.rs_modal *= self.rs_decay;
                }
                if self.rs_cloud > 0.0 && self.cloud_burst > 0 {
                    self.cloud_left = self.cloud_burst;
                    self.cloud_env = 1.0;
                    self.cloud_slow = 1.0;
                    self.cloud_fast = 1.0;
                    self.grain_timer = 1.0;
                    self.grain_amp *= self.rs_cloud;
                }
                for b in self.bands[..self.n_bands].iter_mut() {
                    b.fall = 1.0;
                    b.rise = 0.0;
                }
                let jit = 1.0 + self.restrike_spread * self.rng.bipolar();
                self.restrike_timer = ((self.restrike_period * jit) as u32).max(4);
            }
        }

        // --- stochastic grain cloud -----------------------------------------
        // Each grain is one collision between two small hard bodies: a randomly
        // timed impulse into a randomly chosen short resonance. Rate and level
        // follow the density envelope, so a shake thins out instead of fading.
        let mut click = 0.0f32;
        if self.cloud_left > 0 {
            self.cloud_left -= 1;
            let shape = if self.cloud_shaped {
                // Rise-then-fall: a rainstick swells as the cascade gets going
                // and thins as the tube empties.
                self.cloud_slow *= self.cloud_slow_k;
                self.cloud_fast *= self.cloud_fast_k;
                ((self.cloud_slow - self.cloud_fast) * SHAPE_NORM).clamp(0.0, 1.0)
            } else {
                self.cloud_env *= self.cloud_k;
                self.cloud_env
            };
            self.grain_timer -= 1.0;
            if self.grain_timer <= 0.0 {
                let span = self.grain_hi - self.grain_lo;
                let a = self.grain_amp * (0.20 + 0.80 * shape);
                if span > 0 {
                    // One collision rings a couple of nearby resonances at once.
                    for _ in 0..2 {
                        // Magnitude in [0.35, 1.0] with a *random sign*. A bead
                        // is as likely to strike a wall from one side as the
                        // other, and the sign matters numerically: a strictly
                        // positive impulse train has a DC component, and the
                        // near-DC gain of a low resonator is enormous, so the
                        // one-sided version parked a visible offset under the
                        // rainstick and ocean drum (measured 2.8% of full scale)
                        // that ate headroom and thumped on note_on.
                        let u = self.rng.bipolar();
                        let sign = if u < 0.0 { -1.0 } else { 1.0 };
                        let g = a * 0.7 * (0.35 * sign + 0.65 * u);
                        let k = self.grain_lo + self.rng.below(span);
                        let q = &mut self.partials[k];
                        q.inject += g * q.inj_scale;
                    }
                }
                click = a * self.grain_click;
                let rate =
                    (self.rate1 + (self.rate0 - self.rate1) * shape).clamp(2.0, self.sr * 0.3);
                let jit = 1.0 + self.grain_jitter * self.rng.bipolar();
                self.grain_timer = (self.sr / rate * jit).max(1.0);
            }
        }

        // --- modal bank -------------------------------------------------------
        let drive_src = if self.drive_any {
            self.drive_lp.process(self.rng.bipolar())
        } else {
            0.0
        };
        let mut modal = 0.0f32;
        for i in 0..self.n_partials {
            let q = &mut self.partials[i];
            if q.delay > 0 {
                q.delay -= 1;
                if q.delay == 0 {
                    q.inject += q.weight * q.inj_scale * q.strike;
                }
            } else if q.drive_left > 0 {
                // Ramped noise drive: the partial's energy grows while the
                // window is open. This is the gong bloom and the cuica's bow.
                q.drive_left -= 1;
                q.drive_env += (1.0 - q.drive_env) * q.drive_up;
                q.inject += drive_src * q.drive * q.drive_env * q.drive_scale * q.weight;
            }
            modal += q.mode.process_driven(q.inject);
            q.inject = 0.0;
        }

        // --- shaped noise ------------------------------------------------------
        // One white sample feeds every band; the filters decorrelate them, so
        // there is no point paying for more.
        let white = self.rng.bipolar() + click;
        let mut noise = 0.0f32;
        for i in 0..self.n_bands {
            let b = &mut self.bands[i];
            let y = b.bp.process(white);
            if b.delay > 0 {
                b.delay -= 1;
            } else {
                b.rise += (1.0 - b.rise) * b.rise_k;
                b.fall *= b.fall_k;
                noise += y * b.amp * b.rise * b.fall;
            }
        }

        let mut out = modal * self.modal_gain + noise * self.noise_gain;
        for i in 0..self.n_body {
            out = self.body[i].process(out);
        }
        out *= self.gain * self.choke * ctl(p.level, 1.0, 0.0, 4.0);
        if self.choking {
            self.choke *= self.choke_k;
        }

        if !out.is_finite() {
            // Should be unreachable, but a stuck NaN would poison the whole mix.
            self.reset();
            return 0.0;
        }
        let out = soft_clip(out).clamp(-1.5, 1.5);

        self.age += 1;
        if out.abs() < 2e-4 {
            self.quiet += 1;
        } else {
            self.quiet = 0;
        }
        if self.age >= self.max_life
            || (self.age > self.min_life && self.quiet > self.quiet_limit)
            || (self.choking && self.choke < 1e-4)
        {
            self.active = false;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::{dominant_bin, magnitude_spectrum};

    const SR: f32 = 48_000.0;
    /// Every Kind is asserted to free its voice within this long.
    const MAX_LIFE_S: f32 = 15.5;

    fn params(kind: WorldPercKind) -> WorldPercParams {
        WorldPercParams {
            kind,
            ..Default::default()
        }
    }

    fn render_with(
        p: &WorldPercParams,
        freq: f32,
        vel: f32,
        n: usize,
        sr: f32,
        seed: u64,
    ) -> Vec<f32> {
        let mut v = WorldPercVoice::new(sr);
        let mut rng = Rng::new(seed);
        v.note_on(freq, vel, p, &mut rng);
        (0..n).map(|_| v.render(p)).collect()
    }

    fn render_n(
        kind: WorldPercKind,
        freq: f32,
        vel: f32,
        n: usize,
        sr: f32,
        seed: u64,
    ) -> Vec<f32> {
        render_with(&params(kind), freq, vel, n, sr, seed)
    }

    fn peak(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0f32, |m, &x| m.max(x.abs()))
    }

    fn energy(buf: &[f32]) -> f32 {
        buf.iter().map(|&x| x * x).sum()
    }

    fn rms(buf: &[f32]) -> f32 {
        (energy(buf) / buf.len().max(1) as f32).sqrt()
    }

    /// Everything is turned up at once. Used as the loud end of the range for
    /// the level and headroom tests.
    fn hot(kind: WorldPercKind, art: f32) -> WorldPercParams {
        WorldPercParams {
            kind,
            decay: 4.0,
            brightness: 1.0,
            articulation: art,
            density: 4.0,
            pitch_bend: 3.0,
            bloom: 2.0,
            noise: 2.0,
            humanize: 1.0,
            level: 1.0,
            ..Default::default()
        }
    }

    /// The signal as the saturator sees it, before the saturator.
    ///
    /// Reading `render` directly cannot measure level at all: `soft_clip` is
    /// bounded by +/-1.333 for *any* finite input, so a stage running 30x hot
    /// and a stage running perfectly both report a peak of 1.333, and an
    /// assertion on the output peak passes either way. Rendering at 1/32 level
    /// keeps the signal in the region where `soft_clip` is linear to within
    /// 0.01%, so scaling back by 32 recovers what the stage actually produced.
    fn preclip(p: &WorldPercParams, freq: f32, n: usize, sr: f32, seed: u64) -> Vec<f32> {
        let q = WorldPercParams {
            level: 1.0 / 32.0,
            ..p.clone()
        };
        render_with(&q, freq, 1.0, n, sr, seed)
            .iter()
            .map(|x| x * 32.0)
            .collect()
    }

    #[test]
    fn every_kind_is_audible_across_the_keyboard() {
        for &kind in WorldPercKind::ALL {
            for &note in &[36.0f32, 48.0, 60.0, 72.0] {
                let f = crate::note::note_to_hz(note);
                let buf = render_n(kind, f, 1.0, (SR * 2.0) as usize, SR, 0xA11CE + note as u64);
                let pk = peak(&buf);
                assert!(
                    pk > 0.02,
                    "{} at note {} is near-silent: peak {}",
                    kind.name(),
                    note,
                    pk
                );
            }
        }
    }

    #[test]
    fn bounded_and_finite_at_every_sample_rate() {
        // Extremes on every continuous control, at the ends of the supported
        // rate range, on top and bottom of the keyboard.
        for &sr in &[44_100.0f32, 96_000.0, 192_000.0] {
            for &kind in WorldPercKind::ALL {
                for (i, &(dec, br, art, dens, bendp, bloom)) in [
                    (4.0f32, 1.0f32, 0.0f32, 4.0f32, 3.0f32, 2.0f32),
                    (0.1, 0.0, 1.0, 0.1, -3.0, 0.0),
                    (2.0, 1.0, 0.5, 2.0, 0.0, 1.0),
                ]
                .iter()
                .enumerate()
                {
                    let p = WorldPercParams {
                        kind,
                        tune: if i == 0 { 24.0 } else { -24.0 },
                        decay: dec,
                        brightness: br,
                        articulation: art,
                        density: dens,
                        pitch_bend: bendp,
                        bloom,
                        noise: 2.0,
                        humanize: 1.0,
                        level: 4.0,
                        ..Default::default()
                    };
                    let f = crate::note::note_to_hz(if i == 0 { 96.0 } else { 21.0 });
                    let buf = render_with(&p, f, 1.0, (sr * 1.5) as usize, sr, 0xBEEF + i as u64);
                    assert!(
                        buf.iter().all(|x| x.is_finite()),
                        "{} produced a non-finite sample at {} Hz (case {})",
                        kind.name(),
                        sr,
                        i
                    );
                    let pk = peak(&buf);
                    assert!(
                        pk <= 1.5,
                        "{} exceeded range at {} Hz (case {}): peak {}",
                        kind.name(),
                        sr,
                        i,
                        pk
                    );
                }
            }
        }
    }

    #[test]
    fn peaks_sit_in_a_usable_range() {
        for &kind in WorldPercKind::ALL {
            let buf = render_n(kind, 261.6256, 1.0, (SR * 3.0) as usize, SR, 0x5EED);
            let pk = peak(&buf);
            assert!(
                (0.15..=1.35).contains(&pk),
                "{} peaks at {} — outside the usable 0.15..1.35 window",
                kind.name(),
                pk
            );
        }
    }

    #[test]
    fn no_kind_arrives_at_the_clipper_already_squared_off() {
        // The output peak is worthless as a level check — see `preclip`. This
        // measures the real thing. A kind may lean on the saturator (that is
        // what it is for) but must not be so far past it that its spectrum is
        // replaced by clipping products.
        for &kind in WorldPercKind::ALL {
            for &note in &[36.0f32, 72.0] {
                let f = crate::note::note_to_hz(note);
                for (tag, p) in [
                    ("default", params(kind)),
                    ("hot/open", hot(kind, 0.0)),
                    ("hot/slap", hot(kind, 1.0)),
                ] {
                    let buf = preclip(&p, f, (SR * 2.0) as usize, SR, 0xC0FFEE);
                    let pk = peak(&buf);
                    assert!(
                        pk <= 2.6,
                        "{} [{} note {}] hits the saturator at {} — it is being \
                         squared off, not saturated",
                        kind.name(),
                        tag,
                        note,
                        pk
                    );
                    assert!(
                        pk >= 0.10,
                        "{} [{} note {}] only reaches {} and will need gain downstream",
                        kind.name(),
                        tag,
                        note,
                        pk
                    );
                }
            }
        }
    }

    #[test]
    fn a_noise_driven_mode_settles_at_the_amplitude_it_was_asked_for() {
        // `noise_norm` is the whole basis of the gong bloom and the cuica
        // friction drive. Check the claim directly across the frequency and
        // decay grid the Kinds actually use: the naive decay-only form is wrong
        // by 120x at the bottom of this table and would fail immediately.
        let sr = 48_000.0f32;
        for &f in &[60.0f32, 240.0, 1000.0, 4000.0, 11_000.0] {
            for &t60 in &[0.05f32, 0.5, 3.0, 10.0] {
                let w = 2.0 * PI * f / sr;
                let r = (-6.9078 / (t60 * sr)).exp();
                let mut m = Mode::default();
                m.set(f, t60, sr);
                let mut rng = Rng::new(4321);
                // Unit-variance drive, scaled by the normalisation under test.
                let sigma = (1.0f32 / 3.0).sqrt();
                let k = noise_norm(w, r) / sigma;
                let n = 300_000usize;
                let mut acc = 0.0f64;
                let mut cnt = 0usize;
                for i in 0..n {
                    let y = m.process_driven(rng.bipolar() * k);
                    if i > n / 2 {
                        acc += (y as f64) * (y as f64);
                        cnt += 1;
                    }
                }
                let settled = (acc / cnt as f64).sqrt() as f32;
                assert!(
                    (0.55..1.8).contains(&settled),
                    "a unit drive at {} Hz / {} s t60 settled at {}, not 1.0",
                    f,
                    t60,
                    settled
                );
            }
        }
    }

    #[test]
    fn a_pitch_glide_does_not_change_a_driven_kinds_level() {
        // The cuica and the gongs are driven by noise through resonators whose
        // noise gain rises steeply as they are bent downward. Unless the
        // normalisation follows the glide, pressing the head turns into a
        // volume pedal — and it was 3x, straight into the clipper.
        for &kind in &[
            WorldPercKind::Cuica,
            WorldPercKind::ChauGong,
            WorldPercKind::WindGong,
        ] {
            let mut lo = f32::MAX;
            let mut hi = 0.0f32;
            for &b in &[-3.0f32, -1.0, 0.0, 1.0, 3.0] {
                let p = WorldPercParams {
                    kind,
                    pitch_bend: b,
                    articulation: 1.0,
                    humanize: 0.0,
                    ..Default::default()
                };
                let pk = peak(&preclip(&p, 261.6256, (SR * 1.5) as usize, SR, 0x9111));
                lo = lo.min(pk);
                hi = hi.max(pk);
            }
            assert!(
                hi <= lo * 2.2,
                "{} swings {}x in level across the pitch_bend range ({} .. {})",
                kind.name(),
                hi / lo,
                lo,
                hi
            );
        }
    }

    #[test]
    fn no_kind_leaves_a_dc_offset() {
        // Grain clouds fire hundreds of impulses into low resonators whose gain
        // at DC is enormous, so a one-sided impulse train parks an offset under
        // the whole voice. It eats headroom, thumps at note_on, and biases every
        // saturator downstream.
        for &kind in WorldPercKind::ALL {
            for (tag, p) in [("default", params(kind)), ("hot", hot(kind, 0.0))] {
                let buf = render_with(&p, 261.6256, 1.0, (SR * 3.0) as usize, SR, 0x0DC0);
                let dc = buf.iter().sum::<f32>() / buf.len() as f32;
                let level = rms(&buf).max(1e-6);
                assert!(
                    dc.abs() < 0.05 * level && dc.abs() < 0.01,
                    "{} [{}] carries a DC offset of {} against an rms of {}",
                    kind.name(),
                    tag,
                    dc,
                    level
                );
            }
        }
    }

    #[test]
    fn voices_end_on_silence_not_on_a_step() {
        // Both ways a voice can die — the quiet detector and the hard lifetime
        // cap — have to land on silence. The cap is the dangerous one: a 4x
        // decay tam-tam is still at -38 dBFS when it arrives, and stopping
        // there is a step discontinuity, i.e. a click in the middle of a gong.
        for &kind in WorldPercKind::ALL {
            for &(dec, bl) in &[(1.0f32, 1.0f32), (4.0, 2.0), (0.1, 0.0)] {
                let p = WorldPercParams {
                    kind,
                    decay: dec,
                    bloom: bl,
                    ..Default::default()
                };
                let mut v = WorldPercVoice::new(SR);
                let mut rng = Rng::new(0xDEAD);
                v.note_on(261.6256, 1.0, &p, &mut rng);
                let mut tail = [0.0f32; 128];
                let mut i = 0usize;
                let mut n = 0usize;
                while v.is_active() && n < (SR * MAX_LIFE_S) as usize {
                    tail[i % 128] = v.render(&p);
                    i += 1;
                    n += 1;
                }
                assert!(
                    rms(&tail) < 3e-4,
                    "{} (decay {}, bloom {}) stops dead at {} s with the last 128 \
                     samples still at rms {}",
                    kind.name(),
                    dec,
                    bl,
                    n as f32 / SR,
                    rms(&tail)
                );
            }
        }
    }

    #[test]
    fn every_parameter_survives_garbage() {
        // A parameter arrives from a host automation lane or a preset file and
        // can be anything. NaN is the case that matters: `f32::clamp` *panics*
        // on a NaN bound, and several bounds in this file are computed from
        // parameters, so an unfiltered NaN aborts the audio thread rather than
        // merely sounding wrong.
        let junk = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -1e30];
        for &kind in WorldPercKind::ALL {
            for &b in &junk {
                for field in 0..11 {
                    let mut p = params(kind);
                    match field {
                        0 => p.tune = b,
                        1 => p.key_track = b,
                        2 => p.decay = b,
                        3 => p.brightness = b,
                        4 => p.articulation = b,
                        5 => p.density = b,
                        6 => p.pitch_bend = b,
                        7 => p.bloom = b,
                        8 => p.noise = b,
                        9 => p.humanize = b,
                        _ => p.level = b,
                    }
                    let mut v = WorldPercVoice::new(SR);
                    let mut rng = Rng::new(2);
                    v.note_on(261.6256, 1.0, &p, &mut rng);
                    for i in 0..4096 {
                        let x = v.render(&p);
                        assert!(
                            x.is_finite() && x.abs() <= 1.5,
                            "{} with field {} = {} produced {} at sample {}",
                            kind.name(),
                            field,
                            b,
                            x,
                            i
                        );
                    }
                }
                // ...and so can the note and the velocity.
                let p = params(kind);
                let mut v = WorldPercVoice::new(SR);
                let mut rng = Rng::new(3);
                v.note_on(b, b, &p, &mut rng);
                for _ in 0..4096 {
                    let x = v.render(&p);
                    assert!(
                        x.is_finite() && x.abs() <= 1.5,
                        "{} with freq/velocity {} produced {}",
                        kind.name(),
                        b,
                        x
                    );
                }
            }
        }
        // A host that reports a nonsense sample rate must not take the voice
        // with it either.
        for &sr in &[f32::NAN, f32::INFINITY, 0.0, -48_000.0] {
            let p = params(WorldPercKind::Cabasa);
            let mut v = WorldPercVoice::new(SR);
            v.set_sample_rate(sr);
            let mut rng = Rng::new(4);
            v.note_on(261.6256, 1.0, &p, &mut rng);
            for _ in 0..4096 {
                assert!(
                    v.render(&p).is_finite(),
                    "sample rate {} produced a NaN",
                    sr
                );
            }
        }
    }

    #[test]
    fn every_voice_frees_itself() {
        for &kind in WorldPercKind::ALL {
            let p = WorldPercParams {
                kind,
                decay: 4.0,
                bloom: 2.0,
                density: 0.1,
                humanize: 1.0,
                ..Default::default()
            };
            let mut v = WorldPercVoice::new(SR);
            let mut rng = Rng::new(0xF0F0);
            v.note_on(261.6256, 1.0, &p, &mut rng);
            let limit = (SR * MAX_LIFE_S) as usize;
            let mut n = 0usize;
            while v.is_active() && n < limit {
                v.render(&p);
                n += 1;
            }
            assert!(
                !v.is_active(),
                "{} was still active after {} s",
                kind.name(),
                MAX_LIFE_S
            );
        }
    }

    #[test]
    fn note_on_fully_reinitialises_a_stolen_voice() {
        // Render a long gong, steal the voice mid-ring with a short block, and
        // check the result matches a fresh voice sample for sample.
        let gong = params(WorldPercKind::ChauGong);
        let block = params(WorldPercKind::WoodFish);
        let mut v = WorldPercVoice::new(SR);
        let mut rng = Rng::new(7);
        v.note_on(261.6256, 1.0, &gong, &mut rng);
        for _ in 0..(SR * 0.5) as usize {
            v.render(&gong);
        }
        let mut rng2 = Rng::new(99);
        v.note_on(261.6256, 1.0, &block, &mut rng2);
        let stolen: Vec<f32> = (0..2000).map(|_| v.render(&block)).collect();

        let mut fresh_v = WorldPercVoice::new(SR);
        let mut rng3 = Rng::new(99);
        fresh_v.note_on(261.6256, 1.0, &block, &mut rng3);
        let fresh: Vec<f32> = (0..2000).map(|_| fresh_v.render(&block)).collect();

        for (i, (a, b)) in stolen.iter().zip(fresh.iter()).enumerate() {
            assert!(
                (a - b).abs() < 1e-6,
                "stolen voice carried state at sample {}: {} vs {}",
                i,
                a,
                b
            );
        }
    }

    #[test]
    fn repeated_hits_are_never_identical() {
        // The same voice, the same params, the same note: only the per-hit
        // randomisation can make these differ, and it must.
        for &kind in WorldPercKind::ALL {
            let p = params(kind);
            let mut v = WorldPercVoice::new(SR);
            let mut rng = Rng::new(0x1234_5678);
            let n = (SR * 0.35) as usize;
            let mut hits: Vec<Vec<f32>> = Vec::new();
            for _ in 0..3 {
                v.note_on(261.6256, 1.0, &p, &mut rng);
                hits.push((0..n).map(|_| v.render(&p)).collect());
            }
            for a in 0..hits.len() {
                for b in (a + 1)..hits.len() {
                    let diff: f32 = hits[a]
                        .iter()
                        .zip(hits[b].iter())
                        .map(|(x, y)| (x - y).abs())
                        .sum::<f32>()
                        / n as f32;
                    let level = (energy(&hits[a]) / n as f32).sqrt().max(1e-6);
                    assert!(
                        diff > 0.05 * level,
                        "{} hits {} and {} are effectively identical (mean |diff| {} vs rms {})",
                        kind.name(),
                        a,
                        b,
                        diff,
                        level
                    );
                }
            }
        }
    }

    /// Coarse spectral + envelope fingerprint: six log-spaced band energies
    /// normalised to sum 1, the temporal centroid of the energy (0 = all at the
    /// attack, 1 = all at the end of the buffer), and how long the sound takes
    /// to fall 20 dB below its peak.
    ///
    /// The last term is not decoration. Two kinds can share a spectrum and be
    /// unmistakable by ear purely because one is a 40 ms knock and the other a
    /// 900 ms ring — Temple Blocks and the Nipple Gong are exactly that pair —
    /// and the centroid alone under-reads the difference because a long ring
    /// still puts most of its *energy* near the attack.
    fn signature(buf: &[f32], sr: f32) -> [f32; 8] {
        let n = 16_384usize;
        let mut chunk = vec![0.0f32; n];
        let take = n.min(buf.len());
        chunk[..take].copy_from_slice(&buf[..take]);
        let mag = magnitude_spectrum(&chunk);
        let bin_hz = sr / n as f32;
        let edges = [0.0f32, 150.0, 450.0, 1200.0, 3000.0, 8000.0, f32::MAX];
        let mut bands = [0.0f32; 6];
        for (k, &m) in mag.iter().enumerate().skip(1) {
            let f = k as f32 * bin_hz;
            for b in 0..6 {
                if f >= edges[b] && f < edges[b + 1] {
                    bands[b] += m * m;
                    break;
                }
            }
        }
        let total: f32 = bands.iter().sum::<f32>().max(1e-20);
        let mut sig = [0.0f32; 8];
        for b in 0..6 {
            sig[b] = bands[b] / total;
        }
        let mut num = 0.0f64;
        let mut den = 0.0f64;
        for (i, &x) in buf.iter().enumerate() {
            let e = (x * x) as f64;
            num += e * i as f64;
            den += e;
        }
        sig[6] = (num / den.max(1e-30)) as f32 / buf.len().max(1) as f32;
        // Last frame still within 20 dB of the loudest, as a fraction of the
        // buffer: the "is this a knock or a ring" axis.
        let hop = 256usize;
        let env: Vec<f32> = buf.chunks(hop).map(rms).collect();
        let thr = env.iter().fold(0.0f32, |m, &x| m.max(x)) * 0.1;
        let mut last = 0usize;
        for (i, &e) in env.iter().enumerate() {
            if e > thr {
                last = i;
            }
        }
        sig[7] = last as f32 / env.len().max(1) as f32;
        sig
    }

    #[test]
    fn kinds_are_distinct_from_one_another() {
        let n = (SR * 2.0) as usize;
        let sigs: Vec<[f32; 8]> = WorldPercKind::ALL
            .iter()
            .map(|&k| signature(&render_n(k, 261.6256, 1.0, n, SR, 0xD15C), SR))
            .collect();
        let mut worst = f32::MAX;
        let mut worst_pair = (0usize, 0usize);
        for a in 0..sigs.len() {
            for b in (a + 1)..sigs.len() {
                let d: f32 = sigs[a]
                    .iter()
                    .zip(sigs[b].iter())
                    .map(|(x, y)| (x - y).abs())
                    .sum();
                if d < worst {
                    worst = d;
                    worst_pair = (a, b);
                }
            }
        }
        assert!(
            worst > 0.20,
            "{} and {} are too similar: signature distance {}",
            WorldPercKind::ALL[worst_pair.0].name(),
            WorldPercKind::ALL[worst_pair.1].name(),
            worst
        );
    }

    /// Dominant frequency in Hz over `len` samples starting at `from`.
    fn pitch_at(buf: &[f32], from: usize, len: usize, sr: f32) -> f32 {
        let slice = &buf[from..(from + len).min(buf.len())];
        let mut chunk = vec![0.0f32; len];
        chunk[..slice.len()].copy_from_slice(slice);
        dominant_bin(&chunk) as f32 * sr / len as f32
    }

    #[test]
    fn opera_gongs_bend_in_opposite_directions() {
        // The defining feature of the pair: xiao luo glides up, da luo glides
        // down. Measured as the dominant partial early vs late in the decay.
        let n = (SR * 1.2) as usize;
        let win = 8192;
        let late = (SR * 0.55) as usize;

        let hi = render_n(WorldPercKind::OperaGongHigh, 261.6256, 1.0, n, SR, 0x60_46);
        let hi_a = pitch_at(&hi, 0, win, SR);
        let hi_b = pitch_at(&hi, late, win, SR);
        assert!(
            hi_b > hi_a * 1.05,
            "high opera gong did not rise: {} Hz -> {} Hz",
            hi_a,
            hi_b
        );

        let lo = render_n(WorldPercKind::OperaGongLow, 261.6256, 1.0, n, SR, 0x60_46);
        let lo_a = pitch_at(&lo, 0, win, SR);
        let lo_b = pitch_at(&lo, late, win, SR);
        assert!(
            lo_b < lo_a * 0.95,
            "low opera gong did not fall: {} Hz -> {} Hz",
            lo_a,
            lo_b
        );

        // And the two move in genuinely opposite directions.
        assert!(
            (hi_b - hi_a) > 0.0 && (lo_b - lo_a) < 0.0,
            "opera gong pair did not diverge: high {} -> {}, low {} -> {}",
            hi_a,
            hi_b,
            lo_a,
            lo_b
        );
    }

    #[test]
    fn chau_gong_blooms_upward() {
        // A tam-tam swells: the nonlinear plate keeps pumping energy into its
        // high partials, so HF energy must be *higher* half a second after the
        // strike than immediately after it.
        let n = (SR * 2.0) as usize;
        let buf = render_n(WorldPercKind::ChauGong, 261.6256, 1.0, n, SR, 0x7A47);
        let win = 16_384usize;
        let hf = |from: usize| -> f32 {
            let mut chunk = vec![0.0f32; win];
            let slice = &buf[from..(from + win).min(buf.len())];
            chunk[..slice.len()].copy_from_slice(slice);
            let mag = magnitude_spectrum(&chunk);
            let bin_hz = SR / win as f32;
            mag.iter()
                .enumerate()
                .filter(|(k, _)| *k as f32 * bin_hz > 2000.0)
                .map(|(_, &m)| m * m)
                .sum()
        };
        let early = hf(0);
        let later = hf((SR * 0.55) as usize);
        assert!(
            later > early * 1.25,
            "chau gong did not bloom: HF energy {} -> {}",
            early,
            later
        );
    }

    #[test]
    fn wind_gong_blooms_faster_than_a_chau_gong() {
        // Same mechanism, different timescale: the thin disc is bright already
        // by 250 ms where the tam-tam is still filling in.
        let n = (SR * 2.0) as usize;
        let win = 8192usize;
        let brightness = |kind: WorldPercKind, at: usize| -> f32 {
            let buf = render_n(kind, 261.6256, 1.0, n, SR, 0x1F0);
            let mut chunk = vec![0.0f32; win];
            let slice = &buf[at..(at + win).min(buf.len())];
            chunk[..slice.len()].copy_from_slice(slice);
            let mag = magnitude_spectrum(&chunk);
            let bin_hz = SR / win as f32;
            let mut hi = 0.0f32;
            let mut all = 1e-20f32;
            for (k, &m) in mag.iter().enumerate().skip(1) {
                let e = m * m;
                all += e;
                if k as f32 * bin_hz > 1500.0 {
                    hi += e;
                }
            }
            hi / all
        };
        let at = (SR * 0.25) as usize;
        let wind = brightness(WorldPercKind::WindGong, at);
        let chau = brightness(WorldPercKind::ChauGong, at);
        assert!(
            wind > chau,
            "wind gong should be the brighter of the two at 250 ms: {} vs {}",
            wind,
            chau
        );
    }

    #[test]
    fn rattles_are_granular_not_smooth() {
        // A grain cloud has a spiky, bursty amplitude envelope; a filtered-noise
        // envelope does not. Compare the crest factor of the short-time energy.
        for &kind in &[
            WorldPercKind::Cabasa,
            WorldPercKind::Caxixi,
            WorldPercKind::Maracas,
            WorldPercKind::SleighBells,
            WorldPercKind::RainStick,
            WorldPercKind::OceanDrum,
        ] {
            let p = WorldPercParams {
                kind,
                density: 0.25,
                ..Default::default()
            };
            let buf = render_with(&p, 261.6256, 1.0, (SR * 1.0) as usize, SR, 0x6A17);
            let hop = 64usize;
            let frames: Vec<f32> = buf
                .chunks(hop)
                .map(|c| energy(c) / hop as f32)
                .filter(|e| *e > 0.0)
                .collect();
            assert!(!frames.is_empty(), "{} rendered silence", kind.name());
            let mean: f32 = frames.iter().sum::<f32>() / frames.len() as f32;
            let top = frames.iter().fold(0.0f32, |m, &x| m.max(x));
            assert!(
                top > mean * 6.0,
                "{} short-time energy is too smooth to be granular: peak {} vs mean {}",
                kind.name(),
                top,
                mean
            );
        }
    }

    #[test]
    fn articulation_changes_the_sound() {
        // Open tone vs slap / rim / roll must be audibly different, not a level
        // trim, on every Kind that exposes the distinction.
        for &kind in &[
            WorldPercKind::Darbuka,
            WorldPercKind::Riq,
            WorldPercKind::FrameDrum,
            WorldPercKind::Timbale,
            WorldPercKind::Udu,
            WorldPercKind::Castanets,
            WorldPercKind::Berimbau,
        ] {
            let n = (SR * 1.0) as usize;
            let open = WorldPercParams {
                kind,
                articulation: 0.0,
                humanize: 0.0,
                ..Default::default()
            };
            let slap = WorldPercParams {
                kind,
                articulation: 1.0,
                humanize: 0.0,
                ..Default::default()
            };
            let a = signature(&render_with(&open, 261.6256, 1.0, n, SR, 11), SR);
            let b = signature(&render_with(&slap, 261.6256, 1.0, n, SR, 11), SR);
            let d: f32 = a.iter().zip(b.iter()).map(|(x, y)| (x - y).abs()).sum();
            assert!(
                d > 0.05,
                "{} articulation barely changes anything: distance {}",
                kind.name(),
                d
            );
        }
    }

    #[test]
    fn talking_drum_bend_is_real_and_signed() {
        // Squeeze bends up, release bends down, and the amount follows the knob.
        let n = (SR * 0.8) as usize;
        let win = 8192usize;
        let measure = |art: f32, amt: f32| -> (f32, f32) {
            let p = WorldPercParams {
                kind: WorldPercKind::TalkingDrum,
                articulation: art,
                pitch_bend: amt,
                humanize: 0.0,
                ..Default::default()
            };
            let buf = render_with(&p, 261.6256, 1.0, n, SR, 0x7A1C);
            (
                pitch_at(&buf, 0, win, SR),
                pitch_at(&buf, (SR * 0.4) as usize, win, SR),
            )
        };
        let (up_a, up_b) = measure(0.0, 1.0);
        assert!(
            up_b > up_a * 1.05,
            "squeeze did not raise pitch: {} -> {}",
            up_a,
            up_b
        );
        let (dn_a, dn_b) = measure(1.0, 1.0);
        assert!(
            dn_b < dn_a * 0.95,
            "release did not lower pitch: {} -> {}",
            dn_a,
            dn_b
        );
    }

    #[test]
    fn note_off_only_stops_the_instruments_a_player_can_stop() {
        // A cuica stops when the hand leaves; a gong keeps ringing.
        let p = params(WorldPercKind::Cuica);
        let mut v = WorldPercVoice::new(SR);
        let mut rng = Rng::new(3);
        v.note_on(261.6256, 1.0, &p, &mut rng);
        for _ in 0..(SR * 0.05) as usize {
            v.render(&p);
        }
        v.note_off();
        let mut n = 0usize;
        while v.is_active() && n < (SR * 0.5) as usize {
            v.render(&p);
            n += 1;
        }
        assert!(!v.is_active(), "cuica ignored note_off");

        let g = params(WorldPercKind::ChauGong);
        let mut v = WorldPercVoice::new(SR);
        v.note_on(261.6256, 1.0, &g, &mut rng);
        for _ in 0..(SR * 0.05) as usize {
            v.render(&g);
        }
        v.note_off();
        for _ in 0..(SR * 0.5) as usize {
            v.render(&g);
        }
        assert!(v.is_active(), "chau gong should ring through note_off");
    }

    #[test]
    fn every_kind_has_a_name_and_description() {
        for &kind in WorldPercKind::ALL {
            assert!(!kind.name().is_empty());
            let d = kind.description();
            assert!(d.len() > 20 && d.ends_with('.'), "{}: {}", kind.name(), d);
        }
        assert_eq!(WorldPercKind::ALL.len(), 27);
    }

    #[test]
    fn params_round_trip_as_json() {
        let p = WorldPercParams {
            kind: WorldPercKind::OperaGongLow,
            ..Default::default()
        };
        let s = serde_json::to_string(&p).expect("serialize");
        let back: WorldPercParams = serde_json::from_str(&s).expect("deserialize");
        assert_eq!(back.kind, p.kind);
    }
}
