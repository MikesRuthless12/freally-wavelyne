//! ⛔⛔ **The tape machine — ONE engine** (TASK-641): the record circuits, the
//! tape, the playback head and the transport, for every device that puts a
//! sound on tape.
//!
//! ▶ **Why it is its own module.** `Wavelyne Tape` is the machine on an
//! insert; `Wavelyne Tape Echo`'s tape style is the same machine with a loop
//! round it. Two models would be two answers to what 7½ ips sounds like, found
//! by putting both on one track — *never two of the same*. So the machine is
//! here, and a device holds the parts it needs:
//!
//! - [`Machine`] — the settings, in the machine's own terms (speed, oxide,
//!   bias, drive, headroom, equalisation, head);
//! - [`MachineDesign`] — those settings solved for a sample rate, once a block,
//!   for one of the two modelled tracks ([`Track`]);
//! - [`TapeTrack`] — one channel's state. ⛔ **Two entry points**: [`TapeTrack::run`]
//!   takes a block in place with the magnetisation 8× oversampled (an insert);
//!   [`TapeTrack::tick`] takes ONE sample at the base rate (a feedback loop —
//!   an echo's repeat goes back on tape every pass, and a block cannot be in a
//!   loop shorter than itself);
//! - [`Transport`] — wow and flutter, ONE for both channels, its rates following
//!   the tape's speed;
//! - [`Hiss`] — the tape's noise and its modulation noise.
//!
//! ## The signal path, in order
//!
//! 1. **The record curve** ([`Equalisation`]): a treble pre-emphasis and, on the
//!    American curve, a bass cut — first-order shelves, undone by the matching
//!    playback curve.
//! 2. **Pre-emphasis against the gap loss**: a treble lift that is NOT undone,
//!    its range shrinking with speed.
//! 3. **Bias's treble tilt**: an under-biased tape records brighter, an
//!    over-biased one duller.
//! 4. ⛔ **At 8×** (the only part that makes harmonics): the record and
//!    playback **circuits** (a valve's rounded top at the Headroom), the
//!    **treble saturation** (the Saturation control: loud highs compress before
//!    the lows do), **crossover distortion** below nominal bias, and the
//!    **magnetisation** — the Langevin curve, lagged by direction of travel.
//! 5. **The playback head**: the head bump, the gap loss (`|sin x / x|`, with
//!    `x = π·f·g/v`), the HF loss, an aged oxide's colour, then the playback
//!    curve.
//!
//! ⚠ **At the defaults every stage the M13 upgrade added is OUT**, not merely
//! flat: a Flat curve, no pre-emphasis, nominal bias, 24 dB of headroom, no
//! saturation — so an old project sounds as it did.
//!
//! ⚠ **The honest limit (unchanged).** The magnetisation is not a
//! Jiles-Atherton solve; see `devices::amp`'s note.

use crate::complex::Complex;
use crate::devices::Wobble;
use crate::filter::{flush_denormal, Band, Coefficients, DcBlocker, Svf};
use crate::oversample::Oversampler;
use crate::rng;

/// The capstan speeds `Wavelyne Tape`'s selector offers, in inches per second.
pub(crate) const SPEEDS_IPS: [f64; 3] = [7.5, 15.0, 30.0];

/// ⛔ **The slowest the transport runs**, varispeed and all — Satin's floor.
pub(crate) const MIN_IPS: f64 = 1.875;

/// The fastest.
pub(crate) const MAX_IPS: f64 = 30.0;

/// The speed the machine's own numbers are stated at.
const REFERENCE_IPS: f64 = 15.0;

/// Microns in an inch.
const MICRONS_PER_INCH: f64 = 25_400.0;

/// ⛔ **The playback head's gap as the machine leaves the factory**, in microns
/// — 100 microinches, the gap `Wavelyne Tape` always had.
pub(crate) const GAP_MICRONS: f64 = 2.54;

/// ⛔ **Where the head bump sits at 15 ips**, in hertz. § 2's acceptance names
/// 55 Hz at 15 ips; the bump moves with speed because it comes from the tape's
/// wrap round the head, a fixed length — see [`MachineDesign::bump_hz`].
pub(crate) const BUMP_HZ_AT_15: f64 = 55.0;

/// The head bump's Q.
const BUMP_Q: f64 = 1.2;

/// How many times the magnetisation is oversampled. ⚠ § 2 asks for 8×.
pub(crate) const OVERSAMPLE: usize = 8;

/// ⛔ **How far the transport's wobble can pull the tape**, in seconds — a
/// fixed displacement (a capstan's eccentricity does not know what is being
/// recorded), and latency, because the read head sits that far back.
pub(crate) const WOBBLE_SECONDS: f64 = 0.000_8;

/// How much further back the read sits than the wobble can reach, in samples.
pub(crate) const WOBBLE_MARGIN: f64 = 4.0;

/// ⛔ **The flux the drive is stated at**, in nanowebers per metre: the
/// operating level at which `Wavelyne Tape`'s Input always meant what it says.
/// A Calibration above it drives the tape harder and takes the output down by
/// as much, so a quiet signal comes out at the same level (constant output).
pub(crate) const CALIBRATION_REFERENCE: f64 = 250.0;

/// The Q every simple section here uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// ⛔ **The circuits' knees**, as a fraction of their headroom: linear below,
/// a valve's rounded top above. ⚠ Lower on the negative side, which is the
/// even harmonics a valve stage has and a transistor pair does not.
const CIRCUIT_KNEE_POSITIVE: f64 = 0.5;
/// See [`CIRCUIT_KNEE_POSITIVE`].
const CIRCUIT_KNEE_NEGATIVE: f64 = 0.42;

/// Where the treble saturation's split sits at 15 ips, in hertz. ⚠ It moves
/// with speed: a slower tape packs a high note into a shorter wavelength,
/// which saturates sooner.
const TREBLE_SPLIT_AT_15: f64 = 2_500.0;

/// How hard the Saturation control drives the treble at its top.
const TREBLE_DRIVE: f64 = 6.0;

/// The width, in field units, of the crossover distortion an under-biased tape
/// makes: small signals fall off the bottom of the curve.
const CROSSOVER_WIDTH: f64 = 0.08;

/// How deep the crossover gets at no bias at all.
const CROSSOVER_DEPTH: f64 = 0.6;

/// How far bias tilts the treble at either end of its travel, in decibels.
const BIAS_TILT_DB: f64 = 4.0;

/// Where bias's tilt sits at 15 ips, in hertz.
const BIAS_TILT_AT_15: f64 = 8_000.0;

/// Where pre-emphasis starts lifting at 15 ips, in hertz.
const PRE_EMPHASIS_AT_15: f64 = 3_000.0;

/// ⛔ **Pre-emphasis's range at the slowest speed and at the fastest**, in
/// decibels (Satin's 0–56 dB at 1⅞ ips, 0–27 dB at 30): a fast tape loses
/// less to the gap, so it needs less put back.
const PRE_EMPHASIS_SLOWEST_DB: f64 = 56.0;
/// See [`PRE_EMPHASIS_SLOWEST_DB`].
const PRE_EMPHASIS_FASTEST_DB: f64 = 27.0;

/// Where an aged oxide's treble loss sits at 15 ips, in hertz.
const TREBLE_AT_15: f64 = 6_000.0;

/// Where an aged oxide's low-mid weight sits, in hertz, and how wide.
const BODY_HZ: f64 = 250.0;
/// See [`BODY_HZ`].
const BODY_Q: f64 = 0.8;

/// ⛔ **How far apart an equalisation curve's two corners are**: the curve's
/// time constant sets one, and the shelf flattens a decade beyond it (±20 dB),
/// so a mismatched pair is a tilt rather than an infinite lift.
const EMPHASIS_SPAN: f64 = 10.0;

/// ⛔ **Where the hiss's spectrum stops at 15 ips**, in hertz: tape noise is
/// spatial, so a faster tape puts it an octave higher.
const HISS_CORNER_AT_15: f64 = 24_000.0;

/// ⛔ **Each track's centre from the head's centre line**, in inches — a
/// quarter-inch two-track.
const TRACK_OFFSET_INCHES: f64 = 0.083_5;

/// ⛔ **Each track's width**, in inches — what an azimuth error loses treble
/// across.
const TRACK_WIDTH_INCHES: f64 = 0.075;

/// ⛔ **The furthest an Azimuth control tilts a gap**, in arc-minutes (Satin's ±2).
pub(crate) const MAX_AZIMUTH_ARCMIN: f64 = 2.0;

/// An oxide: how its magnetisation bends and lags, and the colour it leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Formulation {
    /// How hard the curve bends — its coercivity, in this reduced model.
    pub(crate) knee: f64,
    /// How wide the loop is — its retentivity.
    pub(crate) width: f64,
    /// The treble it loses, in decibels.
    pub(crate) treble_db: f64,
    /// The low-mid weight it adds, in decibels.
    pub(crate) body_db: f64,
    /// The treble saturation it brings of its own, `0.0 ..= 1.0` — an old
    /// stock's grain, most between 1 and 8 kHz.
    pub(crate) grain: f64,
}

/// ⛔ **`Wavelyne Tape`'s oxides, in its Formulation selector's order.**
///
/// ⚠ The first three are the ones it always had, unchanged. The fourth, **Aged**
/// (TASK-641), is the older stock the references describe: it saturates sooner
/// and with a wider loop, loses treble, thickens the low mids and is grainy
/// between 1 and 8 kHz.
pub(crate) const FORMULATIONS: [Formulation; 4] = [
    Formulation {
        knee: 1.0,
        width: 0.10,
        treble_db: 0.0,
        body_db: 0.0,
        grain: 0.0,
    },
    Formulation {
        knee: 1.35,
        width: 0.16,
        treble_db: 0.0,
        body_db: 0.0,
        grain: 0.0,
    },
    Formulation {
        knee: 0.8,
        width: 0.06,
        treble_db: 0.0,
        body_db: 0.0,
        grain: 0.0,
    },
    Formulation {
        knee: 1.6,
        width: 0.22,
        treble_db: -2.5,
        body_db: 1.5,
        grain: 0.35,
    },
];

/// ⛔ **An equalisation standard** — the record curve a machine lifts the
/// treble by and the playback curve it takes it back down with. Named
/// generically, by time constant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Equalisation {
    /// No curve.
    #[default]
    Flat,
    /// The international curve for slow tape: 70 µs.
    InternationalSlow,
    /// The international curve for fast tape: 35 µs.
    InternationalFast,
    /// The American curve: 50 µs, and 3180 µs of bass.
    American,
    /// The 30 ips mastering curve: 17.5 µs.
    Mastering,
}

impl Equalisation {
    /// Every standard, in the Record EQ selector's order.
    pub(crate) const ALL: [Self; 5] = [
        Self::Flat,
        Self::InternationalSlow,
        Self::InternationalFast,
        Self::American,
        Self::Mastering,
    ];

    /// The treble time constant, in seconds.
    const fn treble_seconds(self) -> Option<f64> {
        match self {
            Self::Flat => None,
            Self::InternationalSlow => Some(70e-6),
            Self::InternationalFast => Some(35e-6),
            Self::American => Some(50e-6),
            Self::Mastering => Some(17.5e-6),
        }
    }

    /// The bass time constant, in seconds — the American curve's only.
    const fn bass_seconds(self) -> Option<f64> {
        match self {
            Self::American => Some(3_180e-6),
            _ => None,
        }
    }
}

/// ⛔ **What the signal goes through.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Path {
    /// Circuits and tape — the machine.
    #[default]
    Tape,
    /// ⛔ **The circuits alone**: the tape taken out, the record and playback
    /// curves and the valve electronics left in (the references' monitoring
    /// through the electronics, and their bypass-tape switch).
    CircuitsOnly,
    /// ⛔ **Tape without its band-limiting**: the saturation and the bump, but
    /// no gap loss and no HF loss (a modern mode).
    FullBand,
}

/// ⛔ **Which of the two modelled tracks.** A two-track machine's tracks are
/// not identical — two gaps, two bumps, two oxides' worth of variation — and
/// one per side is width (the J37's two tracks).
///
/// ⚠ **Behavioural, by design** (the patents check's D5 principle): track two
/// is track one with fixed small offsets to this model's OWN numbers — never a
/// circuit's element values drawn from tolerances.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Track {
    /// The left track, and both when they are matched.
    #[default]
    One,
    /// The right track, when each side has its own.
    Two,
}

/// Track two's offsets: gap, bump frequency, bump depth (dB), knee, loop width,
/// HF loss — as multipliers, except the bump depth.
const TRACK_TWO: [f64; 6] = [1.06, 0.96, 0.4, 1.04, 1.08, 0.97];

/// ⛔ **The machine, as a panel sets it.** What a device fills in once a
/// block; [`MachineDesign::new`] solves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Machine {
    /// How fast the tape moves, in inches per second — varispeed included.
    pub(crate) speed_ips: f64,
    /// The oxide.
    pub(crate) formulation: Formulation,
    /// The bias, `0.0 ..= 1.0`: 0.5 is nominal, 0 five decibels under, 1 five over.
    pub(crate) bias: f64,
    /// How hard the tape is hit, in decibels — Input and Calibration together.
    pub(crate) drive_db: f64,
    /// The treble saturation, `0.0 ..= 1.0`.
    pub(crate) saturation: f64,
    /// The circuits' headroom above the tape's level, in decibels.
    pub(crate) headroom_db: f64,
    /// What the signal goes through.
    pub(crate) path: Path,
    /// The record curve.
    pub(crate) record_eq: Equalisation,
    /// The playback curve.
    pub(crate) playback_eq: Equalisation,
    /// The pre-emphasis against the gap loss, `0.0 ..= 1.0` of this speed's range.
    pub(crate) pre_emphasis: f64,
    /// How much of the head bump is kept, in decibels.
    pub(crate) head_bump_db: f64,
    /// Where the top starts coming off, in hertz.
    pub(crate) hf_loss_hz: f64,
    /// The playback gap, in microns.
    pub(crate) gap_microns: f64,
    /// How worn the head is, `0.0 ..= 1.0`.
    pub(crate) wear: f64,
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            speed_ips: REFERENCE_IPS,
            formulation: FORMULATIONS[0],
            bias: 0.5,
            drive_db: 0.0,
            saturation: 0.0,
            headroom_db: 24.0,
            path: Path::Tape,
            record_eq: Equalisation::Flat,
            playback_eq: Equalisation::Flat,
            pre_emphasis: 0.0,
            head_bump_db: 2.5,
            hf_loss_hz: 16_000.0,
            gap_microns: GAP_MICRONS,
            wear: 0.2,
        }
    }
}

/// ⛔ **A first-order shelf**: `H(s) = g·(s + ωz)/(s + ωp)`, bilinear with each
/// corner prewarped — a 6 dB/oct curve, which is what a tape equalisation is
/// and what the crate's second-order SVF cannot be exactly.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Shelf {
    /// Feed-forward, now.
    b0: f64,
    /// Feed-forward, one sample back.
    b1: f64,
    /// Feedback, one sample back.
    a1: f64,
}

impl Shelf {
    /// A corner, prewarped for the bilinear transform and kept under Nyquist.
    fn warp(freq_hz: f64, sample_rate: f64) -> f64 {
        let freq = freq_hz.clamp(1.0, sample_rate * 0.45);
        2.0 * sample_rate * (core::f64::consts::PI * freq / sample_rate).tan()
    }

    /// From the prewarped corners and the gain at the top of the band.
    fn from_corners(zero: f64, pole: f64, gain: f64, sample_rate: f64) -> Self {
        let k = 2.0 * sample_rate;
        Self {
            b0: gain * (k + zero) / (k + pole),
            b1: gain * (zero - k) / (k + pole),
            a1: (pole - k) / (k + pole),
        }
    }

    /// ⛔ **Unity at DC**, the shelf above the corners — a treble lift or cut.
    pub(crate) fn treble(zero_hz: f64, pole_hz: f64, sample_rate: f64) -> Self {
        let zero = Self::warp(zero_hz, sample_rate);
        let pole = Self::warp(pole_hz, sample_rate);
        Self::from_corners(zero, pole, pole / zero, sample_rate)
    }

    /// ⛔ **Unity at the top**, the shelf below the corners — a bass lift or cut.
    pub(crate) fn bass(zero_hz: f64, pole_hz: f64, sample_rate: f64) -> Self {
        let zero = Self::warp(zero_hz, sample_rate);
        let pole = Self::warp(pole_hz, sample_rate);
        Self::from_corners(zero, pole, 1.0, sample_rate)
    }

    /// ⛔ **The realised magnitude at `freq_hz`**, in decibels — the drawn
    /// curve, from the same three numbers the audio runs.
    pub(crate) fn magnitude_db_at(self, freq_hz: f64, sample_rate: f64) -> f64 {
        let z = Complex::from_angle(-core::f64::consts::TAU * freq_hz / sample_rate);
        let numerator = Complex::new(self.b0, 0.0) + z * self.b1;
        let denominator = Complex::ONE + z * self.a1;
        20.0 * (numerator.abs() / denominator.abs().max(1e-300))
            .max(1e-10)
            .log10()
    }
}

/// One [`Shelf`]'s memory.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ShelfState {
    /// The last input.
    x1: f64,
    /// The last output.
    y1: f64,
}

impl ShelfState {
    /// One sample through `shelf`.
    pub(crate) fn process(&mut self, shelf: &Shelf, input: f64) -> f64 {
        let output = shelf
            .b0
            .mul_add(input, shelf.b1.mul_add(self.x1, -shelf.a1 * self.y1));
        self.x1 = input;
        self.y1 = flush_denormal(output);
        output
    }

    /// Empty it.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

/// ⛔ **The record curve and the playback curve** for `standard`, as
/// `[treble, bass]` shelves — the playback pair is exactly the record pair's
/// inverse, so a matched pair is flat.
pub(crate) fn equalisation(
    standard: Equalisation,
    record: bool,
    sample_rate: f64,
) -> [Option<Shelf>; 2] {
    let corner = |seconds: f64| 1.0 / (core::f64::consts::TAU * seconds);
    let treble = standard.treble_seconds().map(|seconds| {
        let at = corner(seconds);
        if record {
            Shelf::treble(at, at * EMPHASIS_SPAN, sample_rate)
        } else {
            Shelf::treble(at * EMPHASIS_SPAN, at, sample_rate)
        }
    });
    let bass = standard.bass_seconds().map(|seconds| {
        let at = corner(seconds);
        if record {
            Shelf::bass(at / EMPHASIS_SPAN, at, sample_rate)
        } else {
            Shelf::bass(at, at / EMPHASIS_SPAN, sample_rate)
        }
    });
    [treble, bass]
}

/// ⛔ **The magnetisation's numbers at one rate** — the 8× kernel's and the
/// base rate's are different numbers for the same physics.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Kernel {
    /// The treble split's one-pole coefficient.
    treble_pole: f64,
    /// How hard the treble is saturated; zero is out.
    treble_drive: f64,
    /// The crossover distortion's depth; zero is out.
    crossover: f64,
    /// The oxide's knee.
    knee: f64,
    /// How far the magnetisation catches up per sample while the field rises.
    rise: f64,
    /// … and while it falls. ⛔ The asymmetry IS the loop.
    fall: f64,
    /// The circuits' headroom, as an amplitude.
    headroom: f64,
    /// No tape: the circuits alone.
    circuits_only: bool,
}

/// ⛔ **A [`Machine`] solved for a sample rate, for one track.**
///
/// ⚠ Computed once a block (a `tan` per filter), never per sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MachineDesign {
    /// The drive into the tape, as an amplitude.
    drive: f64,
    /// What the signal goes through.
    path: Path,
    /// The record curve, `[treble, bass]`.
    record: [Option<Shelf>; 2],
    /// The pre-emphasis against the gap loss.
    pre_emphasis: Option<Shelf>,
    /// Bias's treble tilt.
    bias_tilt: Option<Coefficients>,
    /// The kernel at 8×.
    over: Kernel,
    /// The kernel at the base rate, for [`TapeTrack::tick`].
    base: Kernel,
    /// The head bump.
    bump: Coefficients,
    /// The gap loss.
    gap: Coefficients,
    /// The HF loss.
    top: Coefficients,
    /// An aged oxide's treble loss.
    treble: Option<Coefficients>,
    /// An aged oxide's low-mid weight.
    body: Option<Coefficients>,
    /// The playback curve, `[treble, bass]`.
    playback: [Option<Shelf>; 2],
    /// The rate it was solved for.
    sample_rate: f64,
    /// The tape's speed.
    speed_ips: f64,
    /// The playback gap as it really is (wear included), in inches.
    gap_inches: f64,
    /// The bump's frequency.
    bump_hz: f64,
}

impl MachineDesign {
    /// ⛔ **Solve `machine` for `sample_rate`, as `track` hears it.**
    pub(crate) fn new(machine: &Machine, track: Track, sample_rate: f64) -> Self {
        let speed = machine.speed_ips.clamp(MIN_IPS, MAX_IPS);
        let scale = speed / REFERENCE_IPS;
        let two = track == Track::Two;
        let pick = |index: usize| if two { TRACK_TWO[index] } else { 1.0 };
        let nyquist_ish = sample_rate * 0.45;

        let formulation = machine.formulation;
        let knee = formulation.knee * pick(3);
        // ⛔ **Bias sets how linear the tape is** — too little and the small
        // signals fall off the bottom of the curve, too much and the top is
        // erased. The loop narrows as the bias rises (the audible half).
        let bias = machine.bias.clamp(0.0, 1.0);
        let width = formulation.width * pick(4) * (1.4 - bias);
        let under = ((0.5 - bias) * 2.0).max(0.0);
        let treble_amount = (machine.saturation + formulation.grain).clamp(0.0, 1.5);
        let headroom = 10.0_f64.powf(machine.headroom_db / 20.0);
        let circuits_only = machine.path == Path::CircuitsOnly;
        let kernel_at = |rate: f64, steps: i32| {
            let rise = (1.0 - width * 0.5).clamp(0.0, 1.0);
            let fall = (1.0 - width * 1.5).clamp(0.0, 1.0);
            // ⚠ The lag is a coefficient PER SAMPLE at 8×; one base-rate
            // sample is eight of those, so it catches up `1 − (1 − c)⁸`.
            let at_rate = |c: f64| 1.0 - (1.0 - c).powi(steps);
            Kernel {
                treble_pole: 1.0
                    - (-core::f64::consts::TAU * (TREBLE_SPLIT_AT_15 * scale) / rate).exp(),
                treble_drive: treble_amount * TREBLE_DRIVE,
                crossover: under * CROSSOVER_DEPTH,
                knee,
                rise: at_rate(rise),
                fall: at_rate(fall),
                headroom,
                circuits_only,
            }
        };
        #[allow(clippy::cast_precision_loss)]
        let over_rate = sample_rate * OVERSAMPLE as f64;
        let over = kernel_at(over_rate, 1);
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
        let base = kernel_at(sample_rate, OVERSAMPLE as i32);

        let tape = !circuits_only;
        let tilt_db = -(bias - 0.5) * 2.0 * BIAS_TILT_DB;
        let bias_tilt = (tape && tilt_db.abs() > 1e-9).then(|| {
            Band::high_shelf((BIAS_TILT_AT_15 * scale).min(nyquist_ish), FLAT_Q, tilt_db)
                .coefficients(sample_rate)
        });
        let pre_emphasis = (machine.pre_emphasis > 0.0).then(|| {
            let lift_db = machine.pre_emphasis.clamp(0.0, 1.0) * pre_emphasis_range_db(speed);
            let from = PRE_EMPHASIS_AT_15 * scale;
            Shelf::treble(from, from * 10.0_f64.powf(lift_db / 20.0), sample_rate)
        });

        let gap_inches = machine.gap_microns.clamp(0.5, 10.0) * pick(0)
            / MICRONS_PER_INCH
            / (1.0 - machine.wear.clamp(0.0, 1.0) * 0.75).max(0.1);
        let bump_hz = BUMP_HZ_AT_15 * scale * pick(1);
        let bump_db = machine.head_bump_db + if two { TRACK_TWO[2] } else { 0.0 };
        let hf_loss_hz = machine.hf_loss_hz * pick(5);
        // ⚠ Where the `sinc` is 3 dB down: x ≈ 1.3916.
        let gap_corner =
            (1.391_6 * speed / (core::f64::consts::PI * gap_inches)).clamp(1_000.0, nyquist_ish);
        let treble = (formulation.treble_db.abs() > 1e-9).then(|| {
            Band::high_shelf(
                (TREBLE_AT_15 * scale).min(nyquist_ish),
                FLAT_Q,
                formulation.treble_db,
            )
            .coefficients(sample_rate)
        });
        let body = (formulation.body_db.abs() > 1e-9)
            .then(|| Band::bell(BODY_HZ, BODY_Q, formulation.body_db).coefficients(sample_rate));

        Self {
            drive: 10.0_f64.powf(machine.drive_db / 20.0),
            path: machine.path,
            record: equalisation(machine.record_eq, true, sample_rate),
            pre_emphasis,
            bias_tilt,
            over,
            base,
            bump: Band::bell(bump_hz, BUMP_Q, bump_db).coefficients(sample_rate),
            gap: Band::low_pass(gap_corner, FLAT_Q).coefficients(sample_rate),
            top: Band::low_pass(hf_loss_hz, FLAT_Q).coefficients(sample_rate),
            treble: treble.filter(|_| tape),
            body: body.filter(|_| tape),
            playback: equalisation(machine.playback_eq, false, sample_rate),
            sample_rate,
            speed_ips: speed,
            gap_inches,
            bump_hz,
        }
    }

    /// The drive into the tape, as an amplitude.
    pub(crate) const fn drive(&self) -> f64 {
        self.drive
    }

    /// The oxide's knee — its small-signal gain.
    pub(crate) const fn knee(&self) -> f64 {
        self.over.knee
    }

    /// ⛔ **Where the head bump sits**, in hertz.
    #[cfg(test)]
    pub(crate) const fn bump_hz(&self) -> f64 {
        self.bump_hz
    }

    /// ⛔ **The playback head's gap loss at `freq_hz`**, in decibels — the real
    /// formula, `|sin(x)/x|` with `x = π·f·g/v`, which nulls when a whole
    /// wavelength fits the gap.
    pub(crate) fn gap_loss_db(&self, freq_hz: f64) -> f64 {
        let x = core::f64::consts::PI * freq_hz * self.gap_inches / self.speed_ips;
        if x < 1e-9 {
            return 0.0;
        }
        let response = (x.sin() / x).abs().max(1e-6);
        20.0 * response.log10()
    }

    /// ⛔ **The small-signal response at `freq_hz`**, in decibels — the curve
    /// the panel draws: every linear stage in order, the drive and the oxide's
    /// small-signal gain. ⚠ The drawn gap loss is the real `sinc`; the audio
    /// runs its first-order approximation, which agrees in the band.
    pub(crate) fn response_db_at(&self, freq_hz: f64) -> f64 {
        let rate = self.sample_rate;
        let shelves = |pair: &[Option<Shelf>; 2]| -> f64 {
            pair.iter()
                .flatten()
                .map(|shelf| shelf.magnitude_db_at(freq_hz, rate))
                .sum()
        };
        let biquad = |coefficients: Option<Coefficients>| {
            coefficients.map_or(0.0, |c| c.magnitude_db_at(freq_hz, rate))
        };
        // ⚠ The circuits pass a small signal at unity; the tape at its knee.
        let small_signal = if self.over.circuits_only {
            self.drive
        } else {
            self.drive * self.over.knee.max(1e-9)
        };
        let mut db = 20.0 * small_signal.log10();
        db += shelves(&self.record) + shelves(&self.playback);
        db += self
            .pre_emphasis
            .map_or(0.0, |shelf| shelf.magnitude_db_at(freq_hz, rate));
        db += biquad(self.bias_tilt);
        if self.path != Path::CircuitsOnly {
            db += self.bump.magnitude_db_at(freq_hz, rate);
            if self.path == Path::Tape {
                db += self.gap_loss_db(freq_hz) + self.top.magnitude_db_at(freq_hz, rate);
            }
            db += biquad(self.treble) + biquad(self.body);
        }
        db
    }
}

/// ⛔ **Pre-emphasis's range at `speed_ips`**, in decibels: 56 at 1⅞ ips, 27 at
/// 30, falling evenly per octave of speed between.
pub(crate) fn pre_emphasis_range_db(speed_ips: f64) -> f64 {
    let octaves = (speed_ips.clamp(MIN_IPS, MAX_IPS) / MIN_IPS).log2();
    let span = (MAX_IPS / MIN_IPS).log2();
    PRE_EMPHASIS_SLOWEST_DB - (PRE_EMPHASIS_SLOWEST_DB - PRE_EMPHASIS_FASTEST_DB) * octaves / span
}

/// ⛔ **The record and playback circuits**: linear to the knee, then a valve's
/// rounded top that never passes the headroom — lower on the negative side.
///
/// ▶ At 24 dB of headroom nothing a producer sends reaches the knee, so the
/// circuits are exactly out; at 0 dB they are the gritty brick wall the
/// references describe.
pub(crate) fn circuit(input: f64, headroom: f64) -> f64 {
    let headroom = headroom.max(1e-6);
    let level = input / headroom;
    let knee = if level >= 0.0 {
        CIRCUIT_KNEE_POSITIVE
    } else {
        CIRCUIT_KNEE_NEGATIVE
    };
    let magnitude = level.abs();
    if magnitude <= knee {
        return input;
    }
    let room = 1.0 - knee;
    (knee + room * ((magnitude - knee) / room).tanh()).copysign(level) * headroom
}

/// ⛔ **A reduced magnetic hysteresis: the anhysteretic curve, lagged.**
///
/// ▶ **A loop, not a curve.** Magnetisation does not follow the field: it lags
/// it, and which way it lags depends on which way the field is *moving* — so
/// tape distorts a rising edge differently from a falling one, with a memory a
/// static waveshaper cannot have.
///
/// ⚠ **Not the Jiles-Atherton differential equation.** The anhysteretic curve
/// is the Langevin function, which is the right shape; the lag is a one-pole
/// toward it whose rate depends on the direction of travel.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Hysteresis {
    /// Where the magnetisation currently is.
    magnetisation: f64,
    /// The last field, so the direction of travel is known.
    last: f64,
}

impl Hysteresis {
    /// Empty it.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// ⛔ **The Langevin function**, `coth(x) − 1/x`, guarded at zero — the
    /// anhysteretic magnetisation of an assembly of domains, and why tape's
    /// knee is softer than a valve's: it approaches saturation as `1/x`.
    pub(crate) fn langevin(x: f64) -> f64 {
        if x.abs() < 1e-4 {
            // ⚠ The series, because `coth` and `1/x` both blow up at zero and
            // their difference does not. Accurate to 1e-12 over this range.
            return x / 3.0 - x * x * x / 45.0;
        }
        1.0 / x.tanh() - 1.0 / x
    }

    /// One sample of field in, one of magnetisation out.
    pub(crate) fn process(&mut self, field: f64, knee: f64, rise: f64, fall: f64) -> f64 {
        let target = Self::langevin(field * knee * 3.0);
        let rising = field >= self.last;
        self.last = field;
        // ⛔ **The lag is asymmetric**, and that asymmetry IS the loop.
        let coefficient = if rising { rise } else { fall };
        self.magnetisation =
            flush_denormal(coefficient.mul_add(target - self.magnetisation, self.magnetisation));
        self.magnetisation
    }
}

/// ⛔ **The part of the machine that makes harmonics**, one sample at the rate
/// `kernel` was solved for. Free, so the oversampler's closure borrows only the
/// state it needs.
fn magnetise(
    input: f64,
    kernel: &Kernel,
    treble: &mut f64,
    magnet: &mut Hysteresis,
    peaks: &mut [f64; 2],
) -> f64 {
    let mut field = input;
    // The circuits.
    let level = field.abs() / kernel.headroom;
    if level > peaks[0] {
        peaks[0] = level;
    }
    if level > CIRCUIT_KNEE_NEGATIVE {
        field = circuit(field, kernel.headroom);
    }
    if kernel.circuits_only {
        return field;
    }
    // ⛔ The treble saturation: the highs above the split are compressed by an
    // algebraic sigmoid whose strength is the control — so zero is exactly out.
    if kernel.treble_drive > 0.0 {
        *treble = flush_denormal(kernel.treble_pole.mul_add(field - *treble, *treble));
        let high = field - *treble;
        let squeezed = high
            / (kernel.treble_drive * high)
                .mul_add(kernel.treble_drive * high, 1.0)
                .sqrt();
        field = *treble + squeezed;
    }
    // ⛔ Under-biased: the small signals fall off the bottom of the curve.
    if kernel.crossover > 0.0 {
        field -= kernel.crossover * CROSSOVER_WIDTH * (field / CROSSOVER_WIDTH).tanh();
    }
    if field.abs() > peaks[1] {
        peaks[1] = field.abs();
    }
    magnet.process(field, kernel.knee, kernel.rise, kernel.fall)
}

/// ⛔ **One channel of the machine** — every filter's memory, the oversampler
/// and the magnetisation. See the module note for its two entry points.
#[derive(Clone, Debug)]
pub(crate) struct TapeTrack {
    /// The 8× path; `None` for a track only ever [`Self::tick`]ed.
    oversampler: Option<Oversampler>,
    /// The design it is running.
    design: MachineDesign,
    /// The record curve's memory, `[treble, bass]`.
    record: [ShelfState; 2],
    /// The pre-emphasis's memory.
    pre_emphasis: ShelfState,
    /// Bias's tilt.
    bias_tilt: Svf,
    /// The treble saturation's split, at 8×.
    treble_over: f64,
    /// … and at the base rate.
    treble_base: f64,
    /// The magnetisation at 8×.
    magnet_over: Hysteresis,
    /// … and at the base rate.
    magnet_base: Hysteresis,
    /// Removes the offset an asymmetric loop and the circuits leave.
    blocker: DcBlocker,
    /// The head bump.
    bump: Svf,
    /// The gap loss.
    gap: Svf,
    /// The HF loss.
    top: Svf,
    /// An aged oxide's treble.
    treble: Svf,
    /// An aged oxide's weight.
    body: Svf,
    /// The playback curve's memory, `[treble, bass]`.
    playback: [ShelfState; 2],
    /// The hottest the circuits and the tape were driven since the last
    /// [`Self::take_peaks`]: `[circuits as a fraction of headroom, field]`.
    peaks: [f64; 2],
}

impl TapeTrack {
    /// ⛔ **A track sized for the rate and block** — off the audio thread.
    /// `oversampled` is false for a track only ever [`Self::tick`]ed (an
    /// echo's), which then carries no oversampler at all.
    pub(crate) fn new(sample_rate: f64, max_block: usize, oversampled: bool) -> Self {
        let design = MachineDesign::new(&Machine::default(), Track::One, sample_rate);
        let mut track = Self {
            oversampler: oversampled.then(|| Oversampler::new(OVERSAMPLE, max_block.max(1))),
            design,
            record: [ShelfState::default(); 2],
            pre_emphasis: ShelfState::default(),
            bias_tilt: Svf::default(),
            treble_over: 0.0,
            treble_base: 0.0,
            magnet_over: Hysteresis::default(),
            magnet_base: Hysteresis::default(),
            blocker: DcBlocker::new(10.0, sample_rate),
            bump: Svf::default(),
            gap: Svf::default(),
            top: Svf::default(),
            treble: Svf::default(),
            body: Svf::default(),
            playback: [ShelfState::default(); 2],
            peaks: [0.0; 2],
        };
        track.set_design(&design);
        track
    }

    /// ⛔ **The 8× round trip's latency**, in samples at the base rate — zero
    /// for a track that only ticks.
    pub(crate) fn latency_samples(&self) -> f64 {
        self.oversampler
            .as_ref()
            .map_or(0.0, Oversampler::latency_samples)
    }

    /// ⛔ **The design to run from now on** — once a block, before
    /// [`Self::run`] or [`Self::tick`]. ⚠ The filters keep their state, so a
    /// knob move does not click.
    pub(crate) fn set_design(&mut self, design: &MachineDesign) {
        self.design = *design;
        if let Some(tilt) = design.bias_tilt {
            self.bias_tilt.set_coefficients(tilt);
        }
        self.bump.set_coefficients(design.bump);
        self.gap.set_coefficients(design.gap);
        self.top.set_coefficients(design.top);
        if let Some(treble) = design.treble {
            self.treble.set_coefficients(treble);
        }
        if let Some(body) = design.body {
            self.body.set_coefficients(body);
        }
    }

    /// Empty everything.
    pub(crate) fn reset(&mut self) {
        if let Some(oversampler) = &mut self.oversampler {
            oversampler.reset();
        }
        for state in self.record.iter_mut().chain(self.playback.iter_mut()) {
            state.reset();
        }
        self.pre_emphasis.reset();
        for filter in [
            &mut self.bias_tilt,
            &mut self.bump,
            &mut self.gap,
            &mut self.top,
            &mut self.treble,
            &mut self.body,
        ] {
            filter.reset();
        }
        self.treble_over = 0.0;
        self.treble_base = 0.0;
        self.magnet_over.reset();
        self.magnet_base.reset();
        self.blocker.reset();
        self.peaks = [0.0; 2];
    }

    /// ⛔ **The hottest the circuits (as a fraction of their headroom) and the
    /// tape (as a field) were hit since the last call** — a face's lamp and VU.
    pub(crate) fn take_peaks(&mut self) -> [f64; 2] {
        core::mem::take(&mut self.peaks)
    }

    /// The record side: drive, the record curve, pre-emphasis and bias's tilt.
    fn record_side(&mut self, input: f64) -> f64 {
        let design = &self.design;
        let mut signal = input * design.drive;
        for (state, shelf) in self.record.iter_mut().zip(&design.record) {
            if let Some(shelf) = shelf {
                signal = state.process(shelf, signal);
            }
        }
        if let Some(shelf) = &design.pre_emphasis {
            signal = self.pre_emphasis.process(shelf, signal);
        }
        if design.bias_tilt.is_some() {
            signal = self.bias_tilt.process(signal);
        }
        signal
    }

    /// The playback side: the head, an aged oxide's colour, the playback curve.
    fn playback_side(&mut self, input: f64) -> f64 {
        let design = &self.design;
        let mut signal = self.blocker.process(input);
        if design.path != Path::CircuitsOnly {
            signal = self.bump.process(signal);
            if design.path == Path::Tape {
                signal = self.gap.process(signal);
                signal = self.top.process(signal);
            }
            if design.treble.is_some() {
                signal = self.treble.process(signal);
            }
            if design.body.is_some() {
                signal = self.body.process(signal);
            }
        }
        for (state, shelf) in self.playback.iter_mut().zip(&design.playback) {
            if let Some(shelf) = shelf {
                signal = state.process(shelf, signal);
            }
        }
        signal
    }

    /// ⛔⛔ **A block through the machine, in place — the magnetisation at 8×.**
    /// The audio thread: nothing allocated. ⚠ A block longer than the one the
    /// track was sized for runs the kernel at the base rate rather than going
    /// silent.
    pub(crate) fn run(&mut self, lane: &mut [f64]) {
        for sample in lane.iter_mut() {
            *sample = self.record_side(*sample);
        }
        let kernel = self.design.over;
        let base = self.design.base;
        let (treble, magnet, peaks) = (
            &mut self.treble_over,
            &mut self.magnet_over,
            &mut self.peaks,
        );
        let ran = self.oversampler.as_mut().is_some_and(|oversampler| {
            oversampler
                .run(lane, |run| {
                    for sample in run.iter_mut() {
                        *sample = magnetise(*sample, &kernel, treble, magnet, peaks);
                    }
                })
                .is_ok()
        });
        if !ran {
            for sample in lane.iter_mut() {
                *sample = magnetise(
                    *sample,
                    &base,
                    &mut self.treble_base,
                    &mut self.magnet_base,
                    &mut self.peaks,
                );
            }
        }
        for sample in lane.iter_mut() {
            *sample = self.playback_side(*sample);
        }
    }

    /// ⛔⛔ **ONE sample through the machine, at the base rate** — for a loop
    /// (an echo's repeat re-recorded every pass). Same stages, same design; the
    /// magnetisation's lag converted to the base rate.
    pub(crate) fn tick(&mut self, input: f64) -> f64 {
        let recorded = self.record_side(input);
        let base = self.design.base;
        let magnetised = magnetise(
            recorded,
            &base,
            &mut self.treble_base,
            &mut self.magnet_base,
            &mut self.peaks,
        );
        self.playback_side(magnetised)
    }
}

/// ⛔ **How fast the transport's wow or flutter runs against the machine's
/// own**: the tape's speed against 15 ips (a capstan turns faster on a faster
/// tape), times a Rate control in percent.
pub(crate) fn rate_scale(speed_ips: f64, rate_percent: f64) -> f64 {
    speed_ips / REFERENCE_IPS * rate_percent / 100.0
}

/// ⛔ **The transport's wow and flutter — ONE, for both channels**, each with
/// its own rate.
///
/// ⚠ Two of the crate's [`Wobble`], one carrying the wow and one the flutter,
/// so each can run at its own rate; at the machine's own rates their sum is
/// exactly the one generator `Wavelyne Tape` always ran.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Transport {
    /// The slow rate.
    wow: Wobble,
    /// The fast three.
    flutter: Wobble,
}

impl Transport {
    /// ⛔ **Advance one sample and answer the displacement**, `-1.0 ..= 1.0`.
    /// `wow` and `flutter` are depths (`0.0 ..= 1.0`), the scales from
    /// [`rate_scale`].
    pub(crate) fn advance(
        &mut self,
        wow: f64,
        flutter: f64,
        wow_scale: f64,
        flutter_scale: f64,
        sample_rate: f64,
    ) -> f64 {
        self.wow.advance_scaled(wow, 0.0, sample_rate, wow_scale)
            + self
                .flutter
                .advance_scaled(0.0, flutter, sample_rate, flutter_scale)
    }

    /// Put both back at the start.
    pub(crate) fn reset(&mut self) {
        self.wow.reset();
        self.flutter.reset();
    }
}

/// ⛔ **What the tape's noise is set to**, once a block.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct HissSettings {
    /// The hiss, as an amplitude.
    pub(crate) hiss: f64,
    /// The modulation noise, as a fraction of the signal; zero is out.
    pub(crate) asperity: f64,
    /// ⛔ **Auto mute**: the hiss rides on what has gone through lately, so it
    /// fades with the music. Off, it stays once anything has passed — until
    /// the transport resets (never before: silence in is silence out).
    pub(crate) auto_mute: bool,
    /// The hiss's spectrum's one-pole, by speed; zero is white.
    pub(crate) shade: f64,
}

impl HissSettings {
    /// ⛔ **The noise as a machine at `speed_ips` makes it**, at `sample_rate`.
    pub(crate) fn new(
        hiss_db: f64,
        asperity_db: f64,
        auto_mute: bool,
        speed_ips: f64,
        sample_rate: f64,
    ) -> Self {
        let corner = HISS_CORNER_AT_15 * speed_ips / REFERENCE_IPS;
        // ⚠ Above 0.45 of the rate a one-pole is not shaping anything a
        // listener hears, so it is OUT — white, as `Wavelyne Tape` always was.
        let shade = if corner >= sample_rate * 0.45 {
            0.0
        } else {
            (-core::f64::consts::TAU * corner / sample_rate).exp()
        };
        Self {
            hiss: crate::level::from_db(hiss_db),
            asperity: if asperity_db <= -119.9 {
                0.0
            } else {
                crate::level::from_db(asperity_db)
            },
            auto_mute,
            shade,
        }
    }
}

/// ⛔ **The tape's noise, one channel** — hiss and modulation noise, each from
/// its own seeded stream.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hiss {
    /// The hiss's stream.
    noise: rng::Stream,
    /// The modulation noise's.
    asperity: rng::Stream,
    /// The hiss's spectrum's memory.
    shade: f64,
    /// How much has gone through lately, which the hiss rides on.
    activity: f64,
    /// Whether anything has gone through since the last reset.
    heard: bool,
}

impl Hiss {
    /// ⛔ **A channel's noise.** ⚠ `"oxide/hiss"` is the stream `Wavelyne
    /// Tape` always drew from, so its hiss is the same hiss.
    pub(crate) fn new(seed: u64) -> Self {
        Self {
            noise: rng::stream(seed, "oxide/hiss"),
            asperity: rng::stream(seed, "oxide/asperity"),
            shade: 0.0,
            activity: 0.0,
            heard: false,
        }
    }

    /// Empty it. ⚠ The streams run on, as `Wavelyne Tape`'s always did.
    pub(crate) fn reset(&mut self) {
        self.shade = 0.0;
        self.activity = 0.0;
        self.heard = false;
    }

    /// ⛔ **The noise to add to `signal`**, given what is `arriving` at the
    /// machine. ⛔ The hiss only sounds once something has gone through, so
    /// silence in is silence out.
    pub(crate) fn next(&mut self, arriving: f64, signal: f64, set: &HissSettings) -> f64 {
        let level_now = arriving.abs().max(signal.abs());
        self.activity = if level_now > self.activity {
            level_now
        } else {
            (self.activity - level_now).mul_add(0.9999, level_now)
        };
        if self.activity > 1e-6 {
            self.heard = true;
        }
        let mut noise = 0.0;
        // ⚠ With auto mute, exactly the rule `Wavelyne Tape` always had: the
        // hiss rides on the activity, drawn only while there is some.
        let (sounding, gate) = if set.auto_mute {
            (self.activity > 1e-6, self.activity.min(1.0))
        } else {
            (self.heard, 1.0)
        };
        if set.hiss > 1e-9 && sounding {
            let white = self.noise.bipolar();
            let shaped = if set.shade > 0.0 {
                self.shade = flush_denormal(set.shade.mul_add(self.shade - white, white));
                self.shade
            } else {
                white
            };
            noise += shaped * set.hiss * gate;
        }
        if set.asperity > 0.0 && signal != 0.0 {
            noise += self.asperity.bipolar() * set.asperity * signal;
        }
        noise
    }
}

/// ⛔ **The time an azimuth error puts on a track**, in seconds — positive is
/// late. A gap tilted by `arcmin` reads a track `offset` inches off the head's
/// centre `offset·tan(θ)` inches early or late, at `speed_ips`.
pub(crate) fn azimuth_seconds(arcmin: f64, left: bool, speed_ips: f64) -> f64 {
    let angle = (arcmin.clamp(-MAX_AZIMUTH_ARCMIN, MAX_AZIMUTH_ARCMIN) / 60.0).to_radians();
    let offset = if left {
        TRACK_OFFSET_INCHES
    } else {
        -TRACK_OFFSET_INCHES
    };
    offset * angle.tan() / speed_ips.clamp(MIN_IPS, MAX_IPS)
}

/// ⛔ **The read reserve the azimuth needs**, in seconds: the furthest either
/// track can be pulled early, at the slowest speed and the largest angle.
pub(crate) fn azimuth_reserve_seconds() -> f64 {
    azimuth_seconds(MAX_AZIMUTH_ARCMIN, true, MIN_IPS)
}

/// ⛔ **The treble an azimuth error loses**, in decibels at `freq_hz`: across
/// the track's width the gap reads `w·tan(θ)` of wavelength smeared, which is
/// the gap loss's own `|sin(x)/x|` with `x = π·f·w·tan(θ)/v`.
pub(crate) fn azimuth_loss_db(arcmin: f64, speed_ips: f64, freq_hz: f64) -> f64 {
    let angle = (arcmin.clamp(-MAX_AZIMUTH_ARCMIN, MAX_AZIMUTH_ARCMIN) / 60.0).to_radians();
    let x = core::f64::consts::PI * freq_hz * TRACK_WIDTH_INCHES * angle.tan().abs()
        / speed_ips.clamp(MIN_IPS, MAX_IPS);
    if x < 1e-9 {
        return 0.0;
    }
    20.0 * (x.sin() / x).abs().max(1e-6).log10()
}

/// ⛔ **Where the azimuth loss is 3 dB down**, in hertz, or `None` when there
/// is no error to lose anything to.
pub(crate) fn azimuth_corner_hz(arcmin: f64, speed_ips: f64) -> Option<f64> {
    let angle = (arcmin.clamp(-MAX_AZIMUTH_ARCMIN, MAX_AZIMUTH_ARCMIN) / 60.0).to_radians();
    let smear = TRACK_WIDTH_INCHES * angle.tan().abs();
    (smear > 1e-12)
        .then(|| 1.391_6 * speed_ips.clamp(MIN_IPS, MAX_IPS) / (core::f64::consts::PI * smear))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::GATE_RATE;

    /// A design of the default machine with `change` applied.
    fn design_with(change: impl FnOnce(&mut Machine)) -> MachineDesign {
        let mut machine = Machine::default();
        change(&mut machine);
        MachineDesign::new(&machine, Track::One, GATE_RATE)
    }

    /// `track`'s small-signal gain at `freq_hz`, measured by running it.
    fn measured_db(track: &mut TapeTrack, freq_hz: f64, ticked: bool) -> f64 {
        let frames = 32_768;
        let amplitude = 1e-3;
        let input = crate::testing::sine(freq_hz, amplitude, frames, GATE_RATE);
        let mut output = input.clone();
        if ticked {
            for sample in &mut output {
                *sample = track.tick(*sample);
            }
        } else {
            for chunk in output.chunks_mut(256) {
                track.run(chunk);
            }
        }
        let settled = &output[frames / 2..];
        crate::level::to_db(crate::testing::magnitude_at(settled, freq_hz, GATE_RATE) / amplitude)
    }

    #[test]
    fn a_matched_record_and_playback_curve_is_flat() {
        // ⛔ The playback curve is exactly the record curve's inverse — the
        // whole reason a machine aligned to one standard is flat — and a
        // mismatched pair is the tilt a format conversion leaves.
        for standard in Equalisation::ALL {
            let design = design_with(|machine| {
                machine.record_eq = standard;
                machine.playback_eq = standard;
            });
            for freq in [30.0, 300.0, 3_000.0, 15_000.0] {
                let record: f64 = design
                    .record
                    .iter()
                    .flatten()
                    .map(|shelf| shelf.magnitude_db_at(freq, GATE_RATE))
                    .sum();
                let playback: f64 = design
                    .playback
                    .iter()
                    .flatten()
                    .map(|shelf| shelf.magnitude_db_at(freq, GATE_RATE))
                    .sum();
                assert!(
                    (record + playback).abs() < 1e-9,
                    "{standard:?} at {freq} Hz: {record} + {playback}"
                );
            }
        }
    }

    #[test]
    fn each_record_curve_is_its_time_constant() {
        // ⛔ **Each curve against its formula.** The record curve's treble is
        // `|1 + jωτ| / |1 + jωτ/10|` — a 6 dB/oct lift from `1/(2πτ)`, flattening
        // a decade later — and the American curve's bass cut is the same shape
        // round 3180 µs. Asserted below 2 kHz, where the bilinear transform's
        // prewarping has not bent the analog curve by anything measurable.
        for (standard, treble, bass) in [
            (Equalisation::InternationalSlow, Some(70e-6), None),
            (Equalisation::InternationalFast, Some(35e-6), None),
            (Equalisation::American, Some(50e-6), Some(3_180e-6)),
            (Equalisation::Mastering, Some(17.5e-6), None),
        ] {
            let design = design_with(|machine| machine.record_eq = standard);
            for freq in [100.0, 500.0, 1_000.0, 2_000.0] {
                let omega = core::f64::consts::TAU * freq;
                let mut expected = 0.0;
                if let Some(tau) = treble {
                    let lift = (1.0 + (omega * tau).powi(2)).sqrt()
                        / (1.0 + (omega * tau / EMPHASIS_SPAN).powi(2)).sqrt();
                    expected += 20.0 * lift.log10();
                }
                if let Some(tau) = bass {
                    // (s + ω/10)/(s + ω): the record side's bass cut.
                    let corner = 1.0 / tau;
                    let cut = (omega.powi(2) + (corner / EMPHASIS_SPAN).powi(2)).sqrt()
                        / (omega.powi(2) + corner.powi(2)).sqrt();
                    expected += 20.0 * cut.log10();
                }
                let drawn: f64 = design
                    .record
                    .iter()
                    .flatten()
                    .map(|shelf| shelf.magnitude_db_at(freq, GATE_RATE))
                    .sum();
                assert!(
                    (drawn - expected).abs() < 0.05,
                    "{standard:?} at {freq} Hz: {drawn:.3} dB against {expected:.3}"
                );
            }
        }
    }

    #[test]
    fn the_circuits_are_linear_below_their_knee_and_never_pass_their_headroom() {
        // ⛔ The circuit curve against its formula: identity to the knee, and
        // above it `knee + (1 − knee)·tanh((|u| − knee)/(1 − knee))` of the
        // headroom — so at 24 dB of headroom a full-scale signal is untouched.
        let headroom = 2.0;
        for step in -400..=400 {
            let input = f64::from(step) / 50.0;
            let out = circuit(input, headroom);
            let level = input / headroom;
            let knee = if level >= 0.0 {
                CIRCUIT_KNEE_POSITIVE
            } else {
                CIRCUIT_KNEE_NEGATIVE
            };
            let expected = if level.abs() <= knee {
                input
            } else {
                (knee + (1.0 - knee) * ((level.abs() - knee) / (1.0 - knee)).tanh()).copysign(level)
                    * headroom
            };
            assert!(
                (out - expected).abs() < 1e-12,
                "{input}: {out} vs {expected}"
            );
            assert!(out.abs() <= headroom, "{input} passed the headroom: {out}");
        }
        assert_eq!(circuit(1.0, 10.0_f64.powf(24.0 / 20.0)), 1.0);
        // ⚠ Lower on the negative side: the even harmonics.
        assert!(circuit(-0.9, 1.0).abs() < circuit(0.9, 1.0));
    }

    #[test]
    fn the_base_rate_tick_is_the_same_machine_as_the_oversampled_run() {
        // ⛔⛔ **One engine, two entry points**: the base-rate tick an echo's
        // loop runs and the 8× run an insert runs answer the same small-signal
        // response — within a fraction of a decibel, the difference being the
        // oversampler's own filter near the top.
        let design = design_with(|machine| {
            machine.record_eq = Equalisation::American;
            machine.playback_eq = Equalisation::InternationalSlow;
            machine.formulation = FORMULATIONS[3];
            machine.speed_ips = 7.5;
        });
        for freq in [80.0, 1_000.0, 6_000.0] {
            let mut run = TapeTrack::new(GATE_RATE, 256, true);
            run.set_design(&design);
            let mut tick = TapeTrack::new(GATE_RATE, 256, false);
            tick.set_design(&design);
            let ran = measured_db(&mut run, freq, false);
            let ticked = measured_db(&mut tick, freq, true);
            let drawn = design.response_db_at(freq);
            assert!(
                (ran - ticked).abs() < 0.5,
                "at {freq} Hz the run read {ran:.2} dB and the tick {ticked:.2}"
            );
            assert!(
                (ran - drawn).abs() < 1.0,
                "at {freq} Hz the run read {ran:.2} dB and the drawing {drawn:.2}"
            );
        }
        assert_eq!(TapeTrack::new(GATE_RATE, 256, false).latency_samples(), 0.0);
    }

    #[test]
    fn the_treble_saturation_squeezes_the_highs_and_leaves_the_lows() {
        // ⛔ The Saturation control's flavour, measured: a loud high note loses
        // more to it than a loud low one does, which is what makes it a
        // different saturation from the Input's broadband one.
        let level_through = |freq: f64, saturation: f64| {
            let design = design_with(|machine| machine.saturation = saturation);
            let mut track = TapeTrack::new(GATE_RATE, 256, true);
            track.set_design(&design);
            let input = crate::testing::sine(freq, 0.5, 24_000, GATE_RATE);
            let mut output = input;
            for chunk in output.chunks_mut(256) {
                track.run(chunk);
            }
            crate::testing::magnitude_at(&output[12_000..], freq, GATE_RATE)
        };
        let high_loss = level_through(8_000.0, 0.0) / level_through(8_000.0, 1.0);
        let low_loss = level_through(100.0, 0.0) / level_through(100.0, 1.0);
        assert!(
            high_loss > 1.5 && low_loss < 1.1,
            "the highs lost {high_loss:.2}× and the lows {low_loss:.2}×"
        );
    }

    #[test]
    fn the_azimuth_puts_a_track_late_by_its_geometry() {
        // ⛔ **The formula, by hand.** 2′ on a track 0.0835″ off centre at
        // 1⅞ ips is 0.0835·tan(2′)/1.875 = 25.9 µs, and the other track goes the
        // other way; double the speed and it halves.
        let expected = 0.083_5 * (2.0_f64 / 60.0).to_radians().tan() / 1.875;
        assert!((azimuth_seconds(2.0, true, 1.875) - expected).abs() < 1e-12);
        assert!((azimuth_seconds(2.0, false, 1.875) + expected).abs() < 1e-12);
        assert!((azimuth_seconds(2.0, true, 3.75) - expected / 2.0).abs() < 1e-12);
        assert!((azimuth_reserve_seconds() - expected).abs() < 1e-12);
        // And the treble it loses is worse at a slow speed.
        assert!(azimuth_loss_db(2.0, 1.875, 10_000.0) < azimuth_loss_db(2.0, 15.0, 10_000.0));
        assert_eq!(azimuth_loss_db(0.0, 1.875, 10_000.0), 0.0);
        assert!(azimuth_corner_hz(0.0, 15.0).is_none());
    }

    #[test]
    fn pre_emphasis_runs_from_fifty_six_decibels_to_twenty_seven() {
        // ⛔ Satin's numbers: 0–56 dB at 1⅞ ips, 0–27 dB at 30, and the drawn
        // lift reaches toward the range at the top of a slow tape.
        assert!((pre_emphasis_range_db(1.875) - 56.0).abs() < 1e-9);
        assert!((pre_emphasis_range_db(30.0) - 27.0).abs() < 1e-9);
        let flat = design_with(|machine| machine.speed_ips = 7.5);
        let lifted = design_with(|machine| {
            machine.speed_ips = 7.5;
            machine.pre_emphasis = 0.5;
        });
        let lift = lifted.response_db_at(12_000.0) - flat.response_db_at(12_000.0);
        assert!(
            lift > 6.0,
            "half the pre-emphasis lifted 12 kHz by {lift:.2} dB"
        );
        let low = lifted.response_db_at(100.0) - flat.response_db_at(100.0);
        assert!(low.abs() < 0.2, "and moved 100 Hz by {low:.2} dB");
    }

    #[test]
    fn the_rates_follow_the_speed() {
        // ⛔ A capstan turns faster on a faster tape: at 30 ips the wobble runs
        // twice the machine's rate, at 7½ half, and the Rate control on top.
        assert!((rate_scale(30.0, 100.0) - 2.0).abs() < 1e-12);
        assert!((rate_scale(7.5, 100.0) - 0.5).abs() < 1e-12);
        assert!((rate_scale(15.0, 200.0) - 2.0).abs() < 1e-12);
    }

    #[test]
    fn the_hiss_is_silent_until_something_passes_and_stays_without_auto_mute() {
        let set = HissSettings::new(-60.0, -120.0, false, 15.0, GATE_RATE);
        let mut hiss = Hiss::new(1);
        for _ in 0..1_000 {
            assert_eq!(hiss.next(0.0, 0.0, &set), 0.0);
        }
        let _ = hiss.next(0.5, 0.5, &set);
        // ⚠ Long after the signal stopped, it is still there: auto mute off.
        let mut heard = 0.0_f64;
        for _ in 0..200_000 {
            heard = heard.max(hiss.next(0.0, 0.0, &set).abs());
        }
        assert!(heard > 1e-4, "the hiss went away: {heard}");
        // ⛔ With auto mute it fades with the music.
        let muted = HissSettings::new(-60.0, -120.0, true, 15.0, GATE_RATE);
        let mut hiss = Hiss::new(1);
        let _ = hiss.next(0.5, 0.5, &muted);
        let mut tail = 0.0_f64;
        for index in 0..400_000 {
            let value = hiss.next(0.0, 0.0, &muted).abs();
            if index > 300_000 {
                tail = tail.max(value);
            }
        }
        assert!(tail < 1e-5, "auto mute left {tail} of hiss");
    }

    #[test]
    fn modulation_noise_rides_on_the_signal() {
        // ⛔ Asperity is noise times the signal: none on silence, more on more.
        let set = HissSettings::new(-120.0, -50.0, true, 15.0, GATE_RATE);
        let mut hiss = Hiss::new(3);
        let mut quiet = 0.0_f64;
        let mut loud = 0.0_f64;
        for _ in 0..10_000 {
            quiet = quiet.max(hiss.next(0.01, 0.01, &set).abs());
        }
        for _ in 0..10_000 {
            loud = loud.max(hiss.next(0.8, 0.8, &set).abs());
        }
        assert!(loud > quiet * 30.0, "loud {loud} against quiet {quiet}");
        assert!(loud < 0.8 * 0.004, "it is noise ON the signal: {loud}");
    }
}
