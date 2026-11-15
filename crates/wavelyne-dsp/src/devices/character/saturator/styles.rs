//! ⛔⛔ **`Wavelyne Saturator`'s styles** (TASK-641): thirty-five ways to saturate a band, every
//! one named ours, each a voicing round one of the shared kernels (`devices::drive::kernels`).
//!
//! ▶ **The families.** The primary reference counts twenty-eight styles in six families —
//! valve, tape, plain soft clipping, guitar amp (with a cabinet's voicing), transformer and five
//! creative ones — and they are all here, described by what they do (the register's
//! `builderNotes`, never the reference's names). The secondary reference's own families add six:
//! two fuzzes, a starved battery, a torn speaker, a stack of gain stages and a twelve-bit
//! sampler. And the first, **Harmonics**, is the device's own: the Chebyshev basis that dials
//! the second, third, fifth and seventh apart, which is what the Saturator was before it had
//! bands and is still what it is at its defaults.
//!
//! ## One style, one chain
//!
//! A [`Corner`] runs one style on one channel of one band: a creative pre-stage at the base rate
//! (the smear's diffusers, the frequency drop), then **inside the oversampler** the pre-emphasis,
//! the level-dependent squash and supply sag, one to three anti-aliased stages with the band
//! between them, a broken speaker's rattle or a starved supply's gate, and the voicing after;
//! then, back at the base rate, the bit and rate crush where a style has one, and the DC
//! blocker. Every filter inside the oversampler is designed for the rate it runs at.
//!
//! ⛔ **The drive is compensated.** A style's stages are divided by their own answer to a −12 dBFS
//! peak (`compensation`), so turning the drive up adds saturation, not loudness, at the level a
//! producer works at (the reference's own behaviour, its drive with automatic output
//! compensation). The Harmonics style normalises itself.

use crate::devices::drive::kernels::{Kernel, Law, Stage};
use crate::devices::drive::OversamplerBank;
use crate::devices::DryPath;
use crate::filter::{Band, DcBlocker, Hilbert, OnePole, Shape, Svf};
use crate::freqshift::Shifter;
use crate::shaper::Curve;

use super::{SaturatorBasis, SATURATOR_LEVEL_DECAY};

/// ⛔ **The oversampling factors, in the Oversampling selector's order** — `Off` is one.
pub(crate) const FACTORS: [usize; 5] = [1, 2, 4, 8, 16];

/// The most frames a corner is handed at once: the device's tick.
pub(crate) const TICK: usize = 32;

/// Which family a style belongs to — what the face groups its list by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    /// The device's own: the harmonics dialled apart.
    Harmonics,
    /// Valve stages.
    Valve,
    /// Tape.
    Tape,
    /// A plain soft clip at three strengths.
    SoftClip,
    /// Guitar amplifiers, a cabinet's voicing included.
    Amp,
    /// Transformer iron.
    Transformer,
    /// The creative ones.
    Creative,
    /// Fuzzes, starved and broken gear, stacks and samplers.
    Broken,
}

/// What a style does besides its curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Special {
    /// Nothing.
    None,
    /// The Chebyshev basis — the old device, exactly.
    Harmonics,
    /// Smeared in time before it is driven: three diffusers whose spread the drive sets.
    Smear,
    /// Every partial moved down by hertz before a hard drive.
    DropGrit,
    /// Bit depth and sample rate reduced, after the clip. `bits` at its gentlest, `hold` the most
    /// samples held; `fixed` holds them there whatever the drive.
    Crush {
        /// The fewest bits the drive reaches (or the only depth, when fixed).
        bits: f64,
        /// The most samples held.
        hold: f64,
        /// Whether the drive moves them.
        fixed: bool,
    },
    /// A starved supply: the output gated where the stage's own level falls away.
    Starve,
    /// A torn speaker cone: above a threshold, a rattle.
    Rattle,
}

/// ⛔ **One style**, as data.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Voice {
    /// Its name — the selector's label.
    pub(crate) name: &'static str,
    /// Its family. ⚠ What the face groups the list by (TASK-654); read by the tests until then.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) family: Family,
    /// The internal gain into the first stage at a drive of 0 dB, in decibels.
    gain_db: f64,
    /// The first stage's curve.
    first: Kernel,
    /// Every later stage's curve.
    later: Kernel,
    /// The offset into each stage — the even harmonics.
    bias: f64,
    /// How many stages, `1 ..= 3`.
    stages: usize,
    /// The gain into each later stage, in decibels.
    stage_gain_db: f64,
    /// The low-pass between stages, in hertz; zero for none.
    interstage_hz: f64,
    /// How much the level squashes the signal into the curve, `0 ..= 1`.
    squash: f64,
    /// How far the supply sags under load, `0 ..= 1`.
    sag: f64,
    /// The voicing before the curve.
    pre: [Option<Band>; 2],
    /// The voicing after it.
    post: [Option<Band>; 4],
    /// What else it does.
    special: Special,
}

/// A low shelf.
const fn low_shelf(freq_hz: f64, gain_db: f64) -> Option<Band> {
    Some(Band {
        shape: Shape::LowShelf,
        freq_hz,
        q: 0.7,
        gain_db,
    })
}

/// A high shelf.
const fn high_shelf(freq_hz: f64, gain_db: f64) -> Option<Band> {
    Some(Band {
        shape: Shape::HighShelf,
        freq_hz,
        q: 0.7,
        gain_db,
    })
}

/// A bell.
const fn bell(freq_hz: f64, q: f64, gain_db: f64) -> Option<Band> {
    Some(Band {
        shape: Shape::Bell,
        freq_hz,
        q,
        gain_db,
    })
}

/// A low-pass — a cabinet's top, a sampler's anti-alias filter.
const fn low_pass(freq_hz: f64, q: f64) -> Option<Band> {
    Some(Band {
        shape: Shape::LowPass,
        freq_hz,
        q,
        gain_db: 0.0,
    })
}

/// A high-pass — a cabinet's bottom, the bass kept out of a drive.
const fn high_pass(freq_hz: f64) -> Option<Band> {
    Some(Band {
        shape: Shape::HighPass,
        freq_hz,
        q: 0.7,
        gain_db: 0.0,
    })
}

/// The plain voice: one stage of `first`, no voicing.
const fn voice(name: &'static str, family: Family, first: Kernel, gain_db: f64) -> Voice {
    Voice {
        name,
        family,
        gain_db,
        first,
        later: first,
        bias: 0.0,
        stages: 1,
        stage_gain_db: 0.0,
        interstage_hz: 0.0,
        squash: 0.0,
        sag: 0.0,
        pre: [None, None],
        post: [None, None, None, None],
        special: Special::None,
    }
}

/// `tanh`, scaled `p` and `n` on each side.
const fn tanh(p: f64, n: f64) -> Kernel {
    Kernel::asymmetric(Law::Curve(Curve::Tanh), p, n)
}

/// The algebraic sigmoid, scaled.
const fn algebraic(p: f64, n: f64) -> Kernel {
    Kernel::asymmetric(Law::Algebraic, p, n)
}

/// The exponential knee, scaled.
const fn exponential(p: f64, n: f64) -> Kernel {
    Kernel::asymmetric(Law::Exponential, p, n)
}

/// A shaper curve, symmetric.
const fn curve(curve: Curve) -> Kernel {
    Kernel::symmetric(Law::Curve(curve))
}

/// ⛔⛔ **Every style, in the selector's order.** ⚠ Append, never insert: a project stores the
/// index.
pub(crate) const STYLES: [Voice; 35] = [
    // ── The device's own ─────────────────────────────────────────────────────────────────────
    Voice {
        special: Special::Harmonics,
        ..voice("Harmonics", Family::Harmonics, tanh(1.0, 1.0), 0.0)
    },
    // ── Valve: four, from a whisper to a failing tube ────────────────────────────────────────
    // Barely-there warmth: low-order, even-leaning, almost no squash.
    Voice {
        bias: 0.05,
        ..voice("Valve Glow", Family::Valve, tanh(1.25, 0.8), -6.0)
    },
    // A clean stage: modest second and third, a little low lift, an audible top lift.
    Voice {
        bias: 0.1,
        post: [low_shelf(100.0, 1.0), high_shelf(6_000.0, 1.5), None, None],
        ..voice("Valve Stage", Family::Valve, tanh(1.4, 0.8), 0.0)
    },
    // Fuller and juicier: a richer series and more compression as it is pushed.
    Voice {
        bias: 0.15,
        squash: 0.35,
        sag: 0.3,
        post: [low_shelf(150.0, 1.5), None, None, None],
        ..voice("Valve Bloom", Family::Valve, tanh(1.6, 0.7), 4.0)
    },
    // A failing tube: asymmetric, gritty, broken up and sputtering when driven.
    Voice {
        bias: 0.3,
        stages: 2,
        stage_gain_db: 6.0,
        interstage_hz: 5_000.0,
        sag: 0.6,
        post: [high_shelf(4_000.0, -2.0), None, None, None],
        ..voice("Valve Breakup", Family::Valve, exponential(2.5, 0.5), 8.0)
    },
    // ── Tape: four, odd-leaning, symmetric ───────────────────────────────────────────────────
    // A mastering hint: odd-leaning harmonics at a very low level.
    voice("Reel Hint", Family::Tape, algebraic(1.0, 1.0), -8.0),
    // Clean tape: strong odd harmonics and a soft, level-dependent squash over a flat response.
    Voice {
        squash: 0.25,
        ..voice("Reel Clean", Family::Tape, tanh(1.0, 1.0), 2.0)
    },
    // Warm tape: lifted lows, bumps near 1.2 and 14 kHz, a rolled-off top, more squash.
    Voice {
        squash: 0.4,
        post: [
            low_shelf(90.0, 2.0),
            bell(1_200.0, 1.0, 1.0),
            bell(14_000.0, 1.5, 1.0),
            low_pass(17_000.0, 0.7),
        ],
        ..voice("Reel Warm", Family::Tape, tanh(1.0, 1.0), 4.0)
    },
    // Tape far past its level: heavy saturation and squash.
    Voice {
        squash: 0.5,
        post: [high_shelf(8_000.0, -3.0), None, None, None],
        ..voice("Reel Overload", Family::Tape, tanh(1.0, 1.0), 12.0)
    },
    // ── A plain soft clip, three strengths ───────────────────────────────────────────────────
    voice(
        "Soft Clip Light",
        Family::SoftClip,
        algebraic(1.0, 1.0),
        -6.0,
    ),
    voice("Soft Clip Firm", Family::SoftClip, algebraic(1.0, 1.0), 0.0),
    voice("Soft Clip Hard", Family::SoftClip, algebraic(1.0, 1.0), 9.0),
    // ── Amps: nine, each with a cabinet's top and bottom ─────────────────────────────────────
    // Smooth, rounded, compressed mild overdrive.
    Voice {
        stages: 2,
        stage_gain_db: 6.0,
        interstage_hz: 6_000.0,
        squash: 0.3,
        pre: [high_pass(80.0), None],
        post: [low_pass(5_500.0, 0.7), bell(120.0, 0.8, 2.0), None, None],
        ..voice("Amp Round", Family::Amp, tanh(1.2, 0.9), 8.0)
    },
    // A crunchy, mid-forward break-up.
    Voice {
        stages: 2,
        stage_gain_db: 6.0,
        interstage_hz: 6_500.0,
        pre: [bell(800.0, 0.8, 4.0), None],
        post: [
            low_pass(5_000.0, 0.7),
            bell(2_000.0, 1.0, 2.0),
            high_pass(70.0),
            None,
        ],
        ..voice("Amp Crunch", Family::Amp, tanh(1.5, 0.8), 14.0)
    },
    // A high-gain lead: long sustain, a vocal middle.
    Voice {
        stages: 3,
        stage_gain_db: 8.0,
        interstage_hz: 4_500.0,
        squash: 0.4,
        pre: [high_pass(120.0), bell(1_000.0, 0.8, 3.0)],
        post: [
            low_pass(4_800.0, 0.7),
            bell(1_500.0, 1.2, 3.0),
            high_pass(80.0),
            None,
        ],
        ..voice("Amp Lead", Family::Amp, exponential(1.3, 1.0), 22.0)
    },
    // Screaming gain with a bright, fizzy top.
    Voice {
        stages: 3,
        stage_gain_db: 10.0,
        interstage_hz: 9_000.0,
        pre: [high_shelf(3_000.0, 6.0), None],
        post: [low_pass(8_000.0, 1.2), high_pass(90.0), None, None],
        ..voice("Amp Fizz", Family::Amp, curve(Curve::Cubic), 28.0)
    },
    // The power stage pushed: sag, loose lows, output-stage compression.
    Voice {
        squash: 0.4,
        sag: 0.8,
        post: [
            low_shelf(100.0, 3.0),
            low_pass(6_000.0, 0.7),
            bell(400.0, 1.0, -1.0),
            None,
        ],
        ..voice("Amp Sag", Family::Amp, tanh(1.3, 1.0), 12.0)
    },
    // A British rock voicing: mid-heavy, aggressive crunch.
    Voice {
        stages: 2,
        stage_gain_db: 6.0,
        interstage_hz: 6_000.0,
        pre: [bell(1_200.0, 0.7, 5.0), None],
        post: [
            low_pass(5_000.0, 0.7),
            high_pass(90.0),
            bell(2_500.0, 1.0, 2.0),
            None,
        ],
        ..voice("Brit Rock", Family::Amp, tanh(1.4, 0.9), 16.0)
    },
    // A British pop voicing: brighter, cleaner, a chiming top.
    Voice {
        pre: [high_shelf(2_500.0, 4.0), None],
        post: [
            low_pass(7_500.0, 0.7),
            bell(3_000.0, 1.0, 3.0),
            high_pass(80.0),
            None,
        ],
        ..voice("Brit Chime", Family::Amp, algebraic(1.1, 0.9), 6.0)
    },
    // A small American combo: early, loose break-up with fat lows.
    Voice {
        sag: 0.6,
        pre: [low_shelf(150.0, 3.0), None],
        post: [low_pass(4_500.0, 0.7), bell(250.0, 0.8, 2.0), None, None],
        ..voice("Small Combo", Family::Amp, exponential(1.6, 0.7), 10.0)
    },
    // A big high-power stack: open, punchy crunch with strong upper mids.
    Voice {
        stages: 2,
        stage_gain_db: 6.0,
        interstage_hz: 6_500.0,
        pre: [high_pass(100.0), None],
        post: [
            bell(2_200.0, 0.8, 3.0),
            low_pass(5_200.0, 0.7),
            low_shelf(120.0, 2.0),
            None,
        ],
        ..voice("Big Stack", Family::Amp, tanh(1.3, 1.0), 15.0)
    },
    // ── Transformer iron: the lows drive it, the lows carry it ───────────────────────────────
    // Faint, low-weighted harmonics, controlled.
    Voice {
        pre: [low_shelf(150.0, 9.0), None],
        post: [low_shelf(150.0, -9.0), None, None, None],
        ..voice("Iron Faint", Family::Transformer, tanh(1.0, 1.0), -8.0)
    },
    // Low-mid thickening, a little brighter in its upper harmonics than the valves.
    Voice {
        pre: [low_shelf(250.0, 10.0), None],
        post: [low_shelf(250.0, -8.0), None, None, None],
        ..voice("Iron Thick", Family::Transformer, curve(Curve::Cubic), -2.0)
    },
    // Lush, coloured iron with rounded lows.
    Voice {
        squash: 0.2,
        pre: [low_shelf(200.0, 12.0), None],
        post: [
            low_shelf(200.0, -10.0),
            high_shelf(9_000.0, -1.5),
            None,
            None,
        ],
        ..voice("Iron Lush", Family::Transformer, tanh(1.2, 1.0), 2.0)
    },
    // ── The creative five ────────────────────────────────────────────────────────────────────
    // Smeared and stretched in time; the drive sets how far.
    Voice {
        special: Special::Smear,
        ..voice("Smear", Family::Creative, tanh(1.0, 1.0), 0.0)
    },
    // Every partial moved down, then driven hard.
    Voice {
        special: Special::DropGrit,
        ..voice("Drop Grit", Family::Creative, curve(Curve::HardClip), 12.0)
    },
    // The waveform folded back past the threshold: hard and very digital.
    voice("Wave Fold", Family::Creative, curve(Curve::Fold), 6.0),
    // Rectified (the octave up), the DC taken off, a soft clip after.
    Voice {
        stages: 2,
        later: tanh(1.0, 1.0),
        ..voice(
            "Full Wave",
            Family::Creative,
            Kernel::symmetric(Law::FullWave),
            0.0,
        )
    },
    // Bit depth and rate reduced, with the clip.
    Voice {
        special: Special::Crush {
            bits: 3.0,
            hold: 24.0,
            fixed: false,
        },
        ..voice("Bit Crush", Family::Creative, curve(Curve::HardClip), 0.0)
    },
    // ── The broken-gear families ─────────────────────────────────────────────────────────────
    // A transistor fuzz: clipped nearly square.
    Voice {
        stages: 2,
        stage_gain_db: 12.0,
        interstage_hz: 7_000.0,
        post: [low_pass(6_500.0, 0.7), high_pass(60.0), None, None],
        ..voice("Fuzz Box", Family::Broken, exponential(3.0, 1.0), 24.0)
    },
    // Rectified into a fuzz: the octave up, fuzzed.
    Voice {
        stages: 2,
        stage_gain_db: 18.0,
        later: exponential(2.0, 1.0),
        post: [low_pass(7_000.0, 0.7), None, None, None],
        ..voice(
            "Octave Fuzz",
            Family::Broken,
            Kernel::symmetric(Law::FullWave),
            2.0,
        )
    },
    // A dying battery: biased, sagging, gated where the level falls away.
    Voice {
        bias: 0.4,
        sag: 0.9,
        special: Special::Starve,
        ..voice("Starved", Family::Broken, exponential(2.0, 0.4), 16.0)
    },
    // A torn speaker: a rattle above a threshold.
    Voice {
        special: Special::Rattle,
        post: [low_pass(6_000.0, 0.7), None, None, None],
        ..voice("Torn Cone", Family::Broken, tanh(1.2, 1.0), 6.0)
    },
    // Three gain stages into a scooped stack.
    Voice {
        stages: 3,
        stage_gain_db: 10.0,
        interstage_hz: 7_000.0,
        pre: [high_pass(150.0), None],
        post: [
            low_pass(5_000.0, 0.7),
            bell(700.0, 0.8, -3.0),
            bell(2_500.0, 1.0, 3.0),
            None,
        ],
        ..voice("Heavy Stack", Family::Broken, tanh(1.0, 1.0), 30.0)
    },
    // A twelve-bit sampler: its anti-alias filter, its depth, its doubled samples.
    Voice {
        post: [low_pass(11_000.0, 0.7), None, None, None],
        special: Special::Crush {
            bits: 12.0,
            hold: 2.0,
            fixed: true,
        },
        ..voice("Twelve Bit", Family::Broken, algebraic(1.0, 1.0), 0.0)
    },
];

/// ⛔ **The styles' names, in order** — the selectors' labels.
pub(crate) const STYLE_NAMES: [&str; 35] = {
    let mut names = [""; 35];
    let mut i = 0;
    while i < STYLES.len() {
        names[i] = STYLES[i].name;
        i += 1;
    }
    names
};

/// The Harmonics style's index.
pub(crate) const HARMONICS: usize = 0;

/// ⛔ **How far a drive in decibels pushes a creative style's own amount**, `0 ..= 1`: −12 dB is
/// none of it and +36 dB all.
fn amount_of(drive_db: f64) -> f64 {
    ((drive_db + 12.0) / 48.0).clamp(0.0, 1.0)
}

/// ⛔ **The level a style's drive is compensated at**: a −12 dBFS peak.
pub(crate) const REFERENCE: f64 = 0.25;

/// How many points of the reference sine the compensation is measured over.
const REFERENCE_POINTS: usize = 32;

/// ⛔ **A style's stages composed, uncompensated** — each curve with its offset taken back off,
/// the gain between them in.
fn chain(voice: &Voice, drive: f64, x: f64) -> f64 {
    chain_resting(voice, drive, x, &Resting::of(voice))
}

/// ⛔ What [`chain`] reads that the signal does not move: the gain between the stages and each
/// curve at its offset. ⚠ Solved once a compensation, not once a point (TASK-655: a corner whose
/// drive the matrix moves measures it again every tick).
struct Resting {
    /// The gain into each later stage.
    stage_gain: f64,
    /// The first curve at the offset.
    first: f64,
    /// Each later curve at it.
    later: f64,
}

impl Resting {
    /// `voice`'s.
    fn of(voice: &Voice) -> Self {
        Self {
            stage_gain: crate::level::from_db(voice.stage_gain_db),
            first: voice.first.evaluate(voice.bias),
            later: voice.later.evaluate(voice.bias),
        }
    }
}

/// [`chain`] with its resting values solved — the same operations, so the same bits.
fn chain_resting(voice: &Voice, drive: f64, x: f64, resting: &Resting) -> f64 {
    let mut y = voice.first.evaluate(drive * x + voice.bias) - resting.first;
    for _ in 1..voice.stages.clamp(1, 3) {
        y = voice
            .later
            .evaluate(resting.stage_gain.mul_add(y, voice.bias))
            - resting.later;
    }
    y
}

/// ⛔ The reference sine's points, solved once for the process — the compensation's
/// thirty-two `sin`s were paid again every time a drive moved.
fn reference_points() -> &'static [f64; REFERENCE_POINTS] {
    static POINTS: std::sync::OnceLock<[f64; REFERENCE_POINTS]> = std::sync::OnceLock::new();
    POINTS.get_or_init(|| {
        core::array::from_fn(|point| {
            #[allow(clippy::cast_precision_loss)]
            let turn = point as f64 / REFERENCE_POINTS as f64;
            REFERENCE * (core::f64::consts::TAU * turn).sin()
        })
    })
}

/// ⛔⛔ **What a style is compensated by**: a −12 dBFS sine's RMS over the RMS its stages make of
/// it (the offset an asymmetric curve leaves taken out, as the DC blocker takes it), so turning
/// the drive up adds saturation and not loudness at the level a producer works at — the
/// reference's drive with automatic output compensation.
///
/// ⚠ **Measured over a whole cycle, not at the slope through zero or at one point.** Dividing by
/// the small-signal gain (the drive) made a style quieter the harder it was driven — thirty
/// decibels of drive came out thirty decibels down once the curve was flat — and missed a biased
/// valve's own slope; one point of a fold lands anywhere on it. ⚠ Thirty-two evaluations of the
/// chain, so a corner keeps the answer until the style or the drive moves (`Corner::run`).
fn compensation(voice: &Voice, drive: f64) -> f64 {
    let mut sum = 0.0;
    let mut squares = 0.0;
    let resting = Resting::of(voice);
    for x in reference_points() {
        let y = chain_resting(voice, drive, *x, &resting);
        sum += y;
        squares += y * y;
    }
    #[allow(clippy::cast_precision_loss)]
    let count = REFERENCE_POINTS as f64;
    let mean = sum / count;
    let rms = (squares / count - mean * mean).max(0.0).sqrt();
    REFERENCE * core::f64::consts::FRAC_1_SQRT_2 / rms.max(1e-6)
}

/// ⛔ **A style's static curve** — what the face's transfer-curve view draws (TASK-654), and
/// what its stages answer for a signal that barely moves: every stage's curve composed and
/// compensated, without the voicing filters (they are linear, and a curve view is a picture of
/// the shape).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn transfer(style: usize, drive_db: f64, x: f64) -> f64 {
    let voice = STYLES.get(style).copied().unwrap_or(STYLES[1]);
    if voice.special == Special::Harmonics {
        return x;
    }
    let drive = crate::level::from_db(drive_db + voice.gain_db);
    chain(&voice, drive, x) * compensation(&voice, drive)
}

/// The Harmonics style's settings for one tick.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HarmonicsSettings {
    /// The weighted basis.
    pub(crate) basis: SaturatorBasis,
    /// How much the input's level moves the drive.
    pub(crate) dynamics: f64,
    /// The pre-emphasis, designed at the base rate.
    pub(crate) tone: crate::filter::Coefficients,
}

/// What a corner is told each tick.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CornerSettings {
    /// The drive, linear — the band's, with the channel's balance.
    pub(crate) drive: f64,
    /// The same, in decibels, for the creative styles' amounts.
    pub(crate) drive_db: f64,
    /// The character: an extra gain into the curve, in decibels, compensated.
    pub(crate) character_db: f64,
    /// Which oversampling factor, an index into [`FACTORS`].
    pub(crate) choice: usize,
    /// The Harmonics style's.
    pub(crate) harmonics: HarmonicsSettings,
}

/// ⛔⛔ **One style on one channel of one band.** Everything it needs, sized in
/// [`Corner::prepare`], none of it grown in [`Corner::run`].
#[derive(Clone, Debug)]
pub(crate) struct Corner {
    /// The style it was configured for, and the factor. `usize::MAX` for never.
    configured: (usize, usize),
    /// The base rate.
    rate: f64,
    /// The oversamplers, one per factor.
    bank: OversamplerBank,
    /// The voicing before the curve.
    pre: [Svf; 2],
    /// After it.
    post: [Svf; 4],
    /// Between the stages.
    inter: [Svf; 2],
    /// The stages.
    stages: [Stage; 3],
    /// What each stage answers at rest, taken off.
    rest: [f64; 3],
    /// The squash's envelope and its pole at the running rate.
    squash: (f64, f64),
    /// The sag's.
    sag: (f64, f64),
    /// The starved supply's gate envelope and its two poles.
    gate: (f64, f64, f64),
    /// The rattle's high-pass.
    rattle: Svf,
    /// The smear's diffusers.
    smear: [crate::delay::AllPass; 3],
    /// The frequency drop.
    shifter: Shifter,
    /// The crush's held sample and its count.
    hold: (f64, f64),
    /// The DC a curve with a bias, a rectifier or a fold leaves.
    blocker: DcBlocker,
    /// ⛔ The Harmonics style's own state — the old device's, field for field.
    envelope: OnePole,
    /// Its pre-emphasis.
    tone: Svf,
    /// Its normalising level.
    level: f64,
    /// ⛔ The quadrature pair the level reads the signal's envelope through.
    hilbert: Hilbert,
    /// The level, delayed by as long as the oversampler takes to hand a sample to the curve.
    level_delay: DryPath,
    /// The delayed levels of the tick.
    levels: Vec<f64>,
    /// ⛔ The compensation as last measured: the style and the drive it was measured for.
    compensated: (usize, u64, f64),
    /// The working buffer.
    scratch: Vec<f64>,
}

impl Default for Corner {
    fn default() -> Self {
        Self {
            configured: (usize::MAX, usize::MAX),
            rate: 48_000.0,
            bank: OversamplerBank::default(),
            pre: [Svf::default(); 2],
            post: [Svf::default(); 4],
            inter: [Svf::default(); 2],
            stages: [Stage::default(); 3],
            rest: [0.0; 3],
            squash: (0.0, 0.0),
            sag: (0.0, 0.0),
            gate: (0.0, 0.0, 0.0),
            rattle: Svf::default(),
            smear: [
                crate::delay::AllPass::new(1.0, 0.6),
                crate::delay::AllPass::new(1.0, 0.6),
                crate::delay::AllPass::new(1.0, 0.6),
            ],
            shifter: Shifter::new(),
            hold: (0.0, 0.0),
            blocker: DcBlocker::default(),
            envelope: OnePole::default(),
            tone: Svf::default(),
            level: 0.0,
            hilbert: Hilbert::new(),
            level_delay: DryPath::default(),
            levels: Vec::new(),
            compensated: (usize::MAX, 0, 1.0),
            scratch: Vec::new(),
        }
    }
}

/// ⛔ The normalising scale's floor: a scale of zero is a divide by zero.
const LEVEL_FLOOR: f64 = 1e-4;

/// The smear's three diffusers at full spread, in seconds.
const SMEAR_SECONDS: [f64; 3] = [0.0047, 0.0083, 0.0131];

impl Corner {
    /// ⛔ Sized for `rate`. Off the audio thread.
    pub(crate) fn prepare(&mut self, rate: f64) {
        // ⚠ The compensation's reference points made here, off the audio thread.
        let _ = reference_points();
        self.rate = rate;
        self.bank.prepare(&FACTORS, TICK);
        for (diffuser, seconds) in self.smear.iter_mut().zip(SMEAR_SECONDS) {
            *diffuser = crate::delay::AllPass::new(seconds * rate + 2.0, 0.6);
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let longest = crate::oversample::Oversampler::kernel_latency_at(16).ceil() as usize + 2;
        self.level_delay.prepare(longest);
        self.levels = vec![LEVEL_FLOOR; TICK];
        self.scratch = vec![0.0; TICK];
        self.envelope = OnePole::from_time(0.03, rate);
        self.configured = (usize::MAX, usize::MAX);
        self.reset();
    }

    /// The round trip of `choice`'s oversampler, in base samples.
    pub(crate) fn latency(&self, choice: usize) -> f64 {
        self.bank.latency(choice)
    }

    /// ⛔ Empty everything — for a transport stop, or a corner coming back into the blend.
    pub(crate) fn reset(&mut self) {
        self.bank.reset();
        for filter in self
            .pre
            .iter_mut()
            .chain(self.post.iter_mut())
            .chain(self.inter.iter_mut())
        {
            filter.reset();
        }
        self.squash.0 = 0.0;
        self.sag.0 = 0.0;
        self.gate.0 = 0.0;
        self.rattle.reset();
        for diffuser in &mut self.smear {
            diffuser.reset();
        }
        self.shifter.reset();
        self.hold = (0.0, 0.0);
        self.blocker.reset();
        self.envelope.reset();
        self.tone.reset();
        self.level = 0.0;
        self.hilbert.reset();
        self.level_delay.reset();
        let voice = STYLES[self.configured.0.min(STYLES.len() - 1)];
        for stage in &mut self.stages {
            stage.prime(voice.bias);
        }
    }

    /// ⛔ **Designed for `style` at `choice`'s rate** — only when either moved.
    fn configure(&mut self, style: usize, choice: usize) {
        if self.configured == (style, choice) {
            return;
        }
        let style = style.min(STYLES.len() - 1);
        let voice = STYLES[style];
        #[allow(clippy::cast_precision_loss)]
        let high = self.rate * FACTORS[choice.min(FACTORS.len() - 1)] as f64;
        let top = 0.45 * self.rate;
        let design = |band: Option<Band>| -> Svf {
            band.map_or_else(Svf::default, |band| {
                Svf::new(
                    Band {
                        freq_hz: band.freq_hz.min(top),
                        ..band
                    },
                    high,
                )
            })
        };
        let style_moved = self.configured.0 != style;
        for (filter, band) in self.pre.iter_mut().zip(voice.pre) {
            filter.set_coefficients(design(band).coefficients());
        }
        for (filter, band) in self.post.iter_mut().zip(voice.post) {
            filter.set_coefficients(design(band).coefficients());
        }
        let inter = (voice.interstage_hz > 0.0).then_some(Band {
            shape: Shape::LowPass,
            freq_hz: voice.interstage_hz,
            q: 0.7,
            gain_db: 0.0,
        });
        for filter in &mut self.inter {
            filter.set_coefficients(design(inter).coefficients());
        }
        self.rattle = Svf::new(
            Band {
                shape: Shape::HighPass,
                freq_hz: 1_800.0,
                q: 0.7,
                gain_db: 0.0,
            },
            high,
        );
        let pole = |seconds: f64| crate::filter::time_coefficient(seconds, high);
        self.squash.1 = pole(0.020);
        self.sag.1 = pole(0.060);
        self.gate.1 = pole(0.001);
        self.gate.2 = pole(0.025);
        for (index, stage) in self.stages.iter_mut().enumerate() {
            let kernel = if index == 0 { voice.first } else { voice.later };
            stage.set_kernel(kernel);
            self.rest[index] = kernel.evaluate(voice.bias);
        }
        if style_moved {
            self.blocker = DcBlocker::new(
                if voice.special == Special::Harmonics {
                    10.0
                } else {
                    5.0
                },
                self.rate,
            );
        }
        self.configured = (style, choice);
        if style_moved {
            self.reset();
        }
    }

    /// ⛔⛔ **One tick of `input` through `style` into `output`.** The audio thread: nothing
    /// allocated. ⚠ At most [`TICK`] frames.
    pub(crate) fn run(
        &mut self,
        style: usize,
        input: &[f64],
        output: &mut [f64],
        set: &CornerSettings,
    ) {
        let choice = set.choice.min(FACTORS.len() - 1);
        self.configure(style, choice);
        let n = input.len().min(output.len()).min(TICK);
        let voice = STYLES[self.configured.0];
        if voice.special == Special::Harmonics {
            self.harmonics(&input[..n], &mut output[..n], set, choice);
            return;
        }
        let amount = amount_of(set.drive_db);
        let drive = set.drive * crate::level::from_db(voice.gain_db + set.character_db);
        // ── The base rate, before: the creative pre-stages ───────────────────────────────────
        match voice.special {
            Special::Smear => {
                for (diffuser, seconds) in self.smear.iter_mut().zip(SMEAR_SECONDS) {
                    diffuser.set_delay((seconds * self.rate * amount).max(1.0));
                }
                for (slot, x) in self.scratch[..n].iter_mut().zip(&input[..n]) {
                    let mut y = *x;
                    for diffuser in &mut self.smear {
                        y = diffuser.process(y);
                    }
                    *slot = (0.35 * amount).mul_add(*x - y, y) * drive;
                }
            }
            Special::DropGrit => {
                self.shifter.set_shift(20.0 + 280.0 * amount, self.rate);
                for (slot, x) in self.scratch[..n].iter_mut().zip(&input[..n]) {
                    *slot = self.shifter.process(*x).down * drive;
                }
            }
            _ => {
                for (slot, x) in self.scratch[..n].iter_mut().zip(&input[..n]) {
                    *slot = *x * drive;
                }
            }
        }
        // ── Oversampled: the voicing, the dynamics, the stages ───────────────────────────────
        let stage_gain = crate::level::from_db(voice.stage_gain_db);
        let stages = voice.stages.clamp(1, 3);
        let pre = &mut self.pre;
        let post = &mut self.post;
        let inter = &mut self.inter;
        let kernel_stages = &mut self.stages;
        let rest = self.rest;
        let squash = &mut self.squash;
        let sag = &mut self.sag;
        let gate = &mut self.gate;
        let rattle = &mut self.rattle;
        self.bank.run(choice, &mut self.scratch[..n], |run| {
            for sample in run.iter_mut() {
                let mut x = *sample;
                for (filter, band) in pre.iter_mut().zip(voice.pre) {
                    if band.is_some() {
                        x = filter.process(x);
                    }
                }
                // ⚠ Multiplies and adds, never `mul_add` — a call into the C runtime on baseline
                // x86-64, here every oversampled sample of every corner (TASK-655).
                if voice.squash > 0.0 {
                    squash.0 = squash.1 * (squash.0 - x.abs()) + x.abs();
                    x /= voice.squash * squash.0 + 1.0;
                }
                if voice.sag > 0.0 {
                    sag.0 = sag.1 * (sag.0 - x.abs()) + x.abs();
                    x *= (1.0 - voice.sag * 0.5 * sag.0).clamp(0.2, 1.0);
                }
                x = kernel_stages[0].process(x + voice.bias) - rest[0];
                for index in 1..stages {
                    if voice.interstage_hz > 0.0 {
                        x = inter[index - 1].process(x);
                    }
                    x = kernel_stages[index].process(stage_gain * x + voice.bias) - rest[index];
                }
                match voice.special {
                    Special::Rattle => {
                        let excess = (x.abs() - 0.3).max(0.0);
                        x += 0.6 * rattle.process(excess * excess * 4.0 * x.signum());
                    }
                    Special::Starve => {
                        let level = x.abs();
                        let pole = if level > gate.0 { gate.1 } else { gate.2 };
                        gate.0 = pole * (gate.0 - level) + level;
                        let open = (gate.0 / 0.05).min(1.0);
                        x *= open * open;
                    }
                    _ => {}
                }
                for (filter, band) in post.iter_mut().zip(voice.post) {
                    if band.is_some() {
                        x = filter.process(x);
                    }
                }
                *sample = x;
            }
        });
        // ── The base rate, after: the crush, the DC, the compensation ────────────────────────
        if let Special::Crush { bits, hold, fixed } = voice.special {
            let reach = if fixed { 1.0 } else { amount };
            let depth = (16.0 - (16.0 - bits) * reach).max(1.0);
            let steps = (depth - 1.0).exp2();
            let held = 1.0 + (hold - 1.0) * reach;
            for sample in &mut self.scratch[..n] {
                if self.hold.1 <= 0.0 {
                    self.hold.0 = (*sample * steps).round() / steps;
                    self.hold.1 += held;
                }
                self.hold.1 -= 1.0;
                *sample = self.hold.0;
            }
        }
        // ⚠ Measured again only when the style or the drive moved.
        let key = (self.configured.0, drive.to_bits());
        if (self.compensated.0, self.compensated.1) != key {
            self.compensated = (key.0, key.1, compensation(&voice, drive));
        }
        let compensate = self.compensated.2;
        for (out, sample) in output[..n].iter_mut().zip(&self.scratch[..n]) {
            *out = self.blocker.process(*sample) * compensate;
        }
    }

    /// ⛔⛔ **The Harmonics style — the device before it had bands**, every step the old
    /// `Saturator::process`'s, in its order, but one: what the normalising level follows.
    ///
    /// ⚠ **The level follows the signal's envelope, not its sampled peaks** (TASK-641, an
    /// upgrade on purpose). The old device held the peaks of the base-rate samples, and a 3.1 kHz
    /// tone's sampled peaks rise and fall with where the samples happen to land — a beat that is
    /// no harmonic of the tone — while the hold's corner, where a rising peak overtakes the
    /// decaying level, is a kink in the scale. The scale multiplies the harmonics back up, so both
    /// came out as components at −63 dB that no amount of oversampling moved. The envelope of the
    /// quadrature pair, `√(I² + Q²)`, is the amplitude itself — constant for a steady tone, so
    /// there is nothing to beat and no corner — and it is floored at the sample's own magnitude,
    /// so a transient the pair has not caught up with still cannot drive the basis past its range
    /// (on a steady tone the two only graze, at its peaks). An old project differs from what it
    /// rendered by a whisper, or — where its Bias already pushed the basis past its range, and the
    /// seventh order grows sevenfold there — by a little more
    /// (`a_project_from_before_the_bands_renders_close_to_what_it_did`).
    fn harmonics(
        &mut self,
        input: &[f64],
        output: &mut [f64],
        set: &CornerSettings,
        choice: usize,
    ) {
        let n = input.len();
        let factor = FACTORS[choice];
        let h = set.harmonics;
        self.tone.set_coefficients(h.tone);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let kernel_late =
            crate::oversample::Oversampler::kernel_latency_at(factor).round() as usize;
        self.level_delay.set_delay(kernel_late);
        for ((x, slot), scale) in input
            .iter()
            .zip(self.scratch[..n].iter_mut())
            .zip(self.levels[..n].iter_mut())
        {
            let sensed = self.envelope.process(x.abs());
            let moved = set.drive * (1.0 + h.dynamics * sensed * 2.0);
            let pre = self.tone.process(*x) * moved;
            let (in_phase, quadrature) = self.hilbert.process(pre);
            let envelope = in_phase.hypot(quadrature).max(pre.abs());
            self.level = crate::filter::flush_denormal(
                self.level.max(envelope) * SATURATOR_LEVEL_DECAY
                    + envelope * (1.0 - SATURATOR_LEVEL_DECAY),
            );
            *slot = pre;
            // ⚠ Floored AFTER the delay too: the line starts empty, and a scale of zero is a
            // divide by zero.
            *scale = self.level_delay.tick(self.level).max(LEVEL_FLOOR);
        }
        let levels = &self.levels[..n];
        let basis = h.basis;
        self.bank.run(choice, &mut self.scratch[..n], |run| {
            for (group, scale) in run.chunks_mut(factor).zip(levels) {
                for sample in group {
                    *sample = basis.shape(*sample / scale) * scale;
                }
            }
        });
        for (out, sample) in output.iter_mut().zip(&self.scratch[..n]) {
            *out = self.blocker.process(*sample);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{magnitude_at, GATE_RATE};

    /// A corner's settings at `drive_db`, factor 8×.
    fn settings(drive_db: f64) -> CornerSettings {
        CornerSettings {
            drive: crate::level::from_db(drive_db),
            drive_db,
            character_db: 0.0,
            choice: 3,
            harmonics: HarmonicsSettings {
                basis: SaturatorBasis::new([0.25, 0.15, 0.0, 0.0], 0.0),
                dynamics: 0.0,
                tone: Band::high_shelf(3_000.0, core::f64::consts::FRAC_1_SQRT_2, 6.0)
                    .coefficients(GATE_RATE),
            },
        }
    }

    /// `input` through `style`, a tick at a time.
    fn through(style: usize, input: &[f64], drive_db: f64) -> Vec<f64> {
        let mut corner = Corner::default();
        corner.prepare(GATE_RATE);
        let set = settings(drive_db);
        let mut out = vec![0.0; input.len()];
        for (piece, slot) in input.chunks(TICK).zip(out.chunks_mut(TICK)) {
            corner.run(style, piece, slot, &set);
        }
        out
    }

    #[test]
    fn there_are_the_references_twenty_eight_and_more_every_name_its_own() {
        // ⛔ The primary reference's count is twenty-eight, in six families; the secondary's
        // families add six; Harmonics is the device's own.
        let count = |family: Family| STYLES.iter().filter(|v| v.family == family).count();
        assert_eq!(count(Family::Valve), 4);
        assert_eq!(count(Family::Tape), 4);
        assert_eq!(count(Family::SoftClip), 3);
        assert_eq!(count(Family::Amp), 9);
        assert_eq!(count(Family::Transformer), 3);
        assert_eq!(count(Family::Creative), 5);
        assert_eq!(count(Family::Broken), 6);
        assert_eq!(STYLES[HARMONICS].family, Family::Harmonics);
        let mut names: Vec<&str> = STYLE_NAMES.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), STYLES.len(), "two styles share a name");
    }

    #[test]
    fn a_tone_at_the_reference_level_keeps_its_level_at_every_drive() {
        // ⛔ The drive is compensated where a producer works: a −12 dBFS tone through every
        // style but the crushers, the gated one and the two that move it in time or pitch comes
        // out within its voicing's own colour of where it went in, from −12 dB of drive to +36.
        let input: Vec<f64> = crate::testing::sine(400.0, REFERENCE, 24_000, GATE_RATE);
        for (style, voice) in STYLES.iter().enumerate().skip(1) {
            if matches!(
                voice.special,
                Special::Crush { .. } | Special::Starve | Special::DropGrit | Special::Smear
            ) || voice.first.law == Law::FullWave
            {
                continue;
            }
            for drive in [-12.0, 12.0, 36.0] {
                let out = through(style, &input, drive);
                // ⚠ The whole level, not the fundamental: a fold spreads it into harmonics.
                let rms = |signal: &[f64]| {
                    #[allow(clippy::cast_precision_loss)]
                    let mean = signal.iter().map(|s| s * s).sum::<f64>() / signal.len() as f64;
                    mean.sqrt()
                };
                let db = crate::level::to_db(rms(&out[12_000..]) / rms(&input[12_000..]));
                // ⚠ Seven decibels: the compensation measures the curves, and a power stage's
                // sag (the amp styles') takes up to a further seven off when pushed to the top —
                // it is what sag is.
                assert!(
                    db.abs() < 7.0,
                    "{} at {drive} dB answered a −12 dBFS tone at {db:.1} dB",
                    voice.name
                );
            }
        }
    }

    #[test]
    fn every_style_makes_no_sound_out_of_silence() {
        let silence = vec![0.0; 4_096];
        for (style, voice) in STYLES.iter().enumerate() {
            for drive in [-12.0, 0.0, 36.0] {
                let out = through(style, &silence, drive);
                assert!(
                    out.iter().all(|s| *s == 0.0),
                    "{} at {drive} dB made a sound",
                    voice.name
                );
            }
        }
    }

    #[test]
    fn each_style_is_its_formula() {
        // ⛔ TASK-641's *each curve against its formula*, for a style: with no oversampling and
        // no voicing (the styles that have none), a 100 Hz sine comes out as `transfer` — the
        // stages' curves composed and compensated — applied to it. ⚠ Compared peak to peak: the
        // DC blocker takes off the offset an asymmetric curve makes, which the formula keeps.
        let input = crate::testing::sine(100.0, 0.8, 48_000, GATE_RATE);
        let mut checked = 0;
        for (style, voice) in STYLES.iter().enumerate() {
            let plain = voice.pre.iter().all(Option::is_none)
                && voice.post.iter().all(Option::is_none)
                && voice.squash == 0.0
                && voice.sag == 0.0
                && voice.special == Special::None
                && voice.interstage_hz == 0.0;
            if !plain {
                continue;
            }
            let mut corner = Corner::default();
            corner.prepare(GATE_RATE);
            let mut set = settings(6.0);
            set.drive = crate::level::from_db(6.0);
            set.choice = 0;
            let mut out = vec![0.0; input.len()];
            for (piece, slot) in input.chunks(TICK).zip(out.chunks_mut(TICK)) {
                corner.run(style, piece, slot, &set);
            }
            let span = |values: &mut dyn Iterator<Item = f64>| {
                let (low, high) =
                    values.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
                high - low
            };
            let measured = span(&mut out[24_000..].iter().copied());
            let formula = span(&mut input[24_000..].iter().map(|x| transfer(style, 6.0, *x)));
            assert!(
                (measured / formula - 1.0).abs() < 0.03,
                "{}: {measured:.4} peak to peak against the formula's {formula:.4}",
                voice.name
            );
            checked += 1;
        }
        assert!(
            checked >= 6,
            "only {checked} styles had no voicing to test bare"
        );
    }

    #[test]
    fn the_valve_styles_lean_even_and_the_tape_styles_lean_odd() {
        // ⛔ The register's descriptions, measured: valves are asymmetric (a second harmonic),
        // tape is symmetric (odd only).
        let input = crate::testing::sine(400.0, 0.5, 48_000, GATE_RATE);
        let ratio = |style: usize| {
            let out = through(style, &input, 12.0);
            let settled = &out[24_000..];
            magnitude_at(settled, 800.0, GATE_RATE) / magnitude_at(settled, 1_200.0, GATE_RATE)
        };
        for (style, voice) in STYLES.iter().enumerate() {
            match voice.family {
                Family::Valve => assert!(ratio(style) > 0.3, "{} is not even-leaning", voice.name),
                Family::Tape => assert!(ratio(style) < 0.05, "{} is not odd-leaning", voice.name),
                _ => {}
            }
        }
    }
}
