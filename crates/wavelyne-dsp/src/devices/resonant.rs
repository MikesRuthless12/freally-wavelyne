//! `Wavelyne Filter` — the self-oscillating multimode filter, raised to four
//! filters (TASK-645: the dual-filter reference's responses, saturation and
//! modulation; the multi-filter reference's four filters, eight shapes, eleven
//! styles, routing, delays and pans; every name ours).
//!
//! ⛔ **The saturating element is INSIDE the feedback loop**, which is the whole
//! difference between a filter that self-oscillates musically and one that
//! blows up. A resonance control that multiplied the feedback and clipped the
//! *output* would be stable and would not sound like a ladder at all: the
//! nonlinearity has to be in the path the resonance goes round, so the loop
//! gain falls as the oscillation grows and the amplitude settles by itself.
//!
//! ⚠ **The styles are saturation placements and curves, not labels.** A ladder
//! saturates at every stage, a diode ladder harder and asymmetrically, a
//! state-variable only in the feedback; the eight styles TASK-645 adds are more
//! of those choices ([`Style`]). `two_topologies_are_not_one_device` and
//! `the_eleven_styles_are_eleven_sounds` are the gates: if two measure the
//! same, one of them is wrong.
//!
//! ## ⛔ Four filters, and filter 1 is the one it always had
//!
//! A project saved before TASK-645 keeps its controls by position, so **filter
//! 1 is the old filter**: Cutoff, Resonance, Drive, and its Topology, Slope and
//! Mode — whose lists cannot grow. Filter 1's appended Style, Shape and Slope
//! therefore open with a *follow* choice (`Topology`, `Mode`, `Slope`) meaning
//! "what the old control says", and carry only the styles, shapes and slopes the
//! old lists lack. Filters 2–4 carry the whole lists. At the defaults (one
//! filter, every appended control at its first choice or zero) the device is
//! the one it was — with one deliberate exception, below.
//!
//! ## ⛔ The self-oscillation is tuned
//!
//! TASK-645's verify: **self-oscillation tracks pitch within 5 cents.** The
//! ladder's feedback is read from the last stage's trapezoidal state a sample
//! late — half a sample of delay and a gain of `1/cos(ωT/2)` round the loop —
//! so the loop's −180° fell below the cutoff: 28 cents flat at 1 kHz, more
//! higher up. Each ladder's warped gain is now solved so that the crossing
//! lands ON the cutoff ([`tuned_gain`]); below a few hundred hertz nothing
//! moves, and at 1 kHz a resonant filter sounds 28 cents higher than it used to
//! — where its panel always said it was.

use crate::complex::Complex;
use crate::delay::{DelayLine, LagrangeKernel};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::drive_character::{Character, DriveStage};
use crate::devices::motion::{
    MidiValue, Motion, MotionSettings, MotionState, Source, TriggerFrom, Wave, GRID_BEATS,
};
use crate::devices::Params;
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Shape, Svf, Taps};
use crate::level;
use crate::oversample::Oversampler;
use crate::shaper::{Curve, Shaper};

/// The most filters `Wavelyne Filter` runs.
const MAX_FILTERS: usize = 4;

/// The most poles a ladder runs: 48 dB an octave.
const MAX_POLES: usize = 8;

/// The longest per-filter delay, in milliseconds.
const MAX_FILTER_DELAY_MS: f64 = 50.0;

/// ⛔ The stream the random sources draw from — its own (Gate 4).
const DOMAIN: &str = "fx/filter/motion";

/// ⛔ **The eleven styles**, in filters 2–4's Style selector's order — the
/// reference's count, each named and voiced here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    /// The transistor ladder it always had: the singing self-oscillation.
    Ladder,
    /// The diode ladder it always had: rough and sharp.
    Diode,
    /// The state variable it always had: smooth and fairly clean.
    StateVariable,
    /// Very smooth, a soft resonance.
    Creamy,
    /// A heavy overdrive of its own.
    Overdrive,
    /// A moderate distortion and a clean, whistling resonance.
    Whistle,
    /// A juicy drive and a strong self-oscillation in the low end.
    LowGrowl,
    /// Wild and extreme.
    Wild,
    /// A warm overdrive.
    Warm,
    /// A softer warm overdrive.
    SoftWarm,
    /// Fully linear: no drive, no clipping.
    Clean,
}

impl Style {
    /// Filters 2–4's labels, in order.
    const NAMES: &'static [&'static str] = &[
        "Ladder",
        "Diode",
        "State variable",
        "Creamy",
        "Overdrive",
        "Whistle",
        "Low Growl",
        "Wild",
        "Warm",
        "Soft Warm",
        "Clean",
    ];

    /// The style at filters 2–4's selector index.
    const fn at(index: usize) -> Self {
        match index {
            1 => Self::Diode,
            2 => Self::StateVariable,
            3 => Self::Creamy,
            4 => Self::Overdrive,
            5 => Self::Whistle,
            6 => Self::LowGrowl,
            7 => Self::Wild,
            8 => Self::Warm,
            9 => Self::SoftWarm,
            10 => Self::Clean,
            _ => Self::Ladder,
        }
    }

    /// Whether its core is a ladder (else a state variable).
    const fn ladder(self) -> bool {
        !matches!(self, Self::StateVariable | Self::Creamy | Self::Clean)
    }
}

/// ⛔ Filter 1's Style selector: `Topology` (the old control decides between
/// the first three) and the eight it lacked.
const FILTER1_STYLES: &[&str] = &[
    "Topology",
    "Creamy",
    "Overdrive",
    "Whistle",
    "Low Growl",
    "Wild",
    "Warm",
    "Soft Warm",
    "Clean",
];

/// The eight shapes, in filters 2–4's Shape selector's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FilterShape {
    /// Low pass.
    LowPass,
    /// Band pass.
    BandPass,
    /// High pass.
    HighPass,
    /// Notch.
    Notch,
    /// A bell: the resonance is its gain.
    Bell,
    /// A low shelf: the resonance is its gain.
    LowShelf,
    /// A high shelf: the resonance is its gain.
    HighShelf,
    /// An all-pass.
    AllPass,
}

impl FilterShape {
    /// Filters 2–4's labels.
    const NAMES: &'static [&'static str] = &[
        "Low pass",
        "Band pass",
        "High pass",
        "Notch",
        "Bell",
        "Low shelf",
        "High shelf",
        "All pass",
    ];

    /// The shape at filters 2–4's selector index.
    const fn at(index: usize) -> Self {
        match index {
            1 => Self::BandPass,
            2 => Self::HighPass,
            3 => Self::Notch,
            4 => Self::Bell,
            5 => Self::LowShelf,
            6 => Self::HighShelf,
            7 => Self::AllPass,
            _ => Self::LowPass,
        }
    }

    /// Whether it is one of the four the ladders make (else an SVF shape).
    const fn classic(self) -> bool {
        matches!(
            self,
            Self::LowPass | Self::BandPass | Self::HighPass | Self::Notch
        )
    }

    /// The state-variable core's shape for it.
    const fn svf(self) -> Shape {
        match self {
            Self::LowPass => Shape::LowPass,
            Self::BandPass => Shape::BandPass,
            Self::HighPass => Shape::HighPass,
            Self::Notch => Shape::Notch,
            Self::Bell => Shape::Bell,
            Self::LowShelf => Shape::LowShelf,
            Self::HighShelf => Shape::HighShelf,
            Self::AllPass => Shape::AllPass,
        }
    }
}

/// ⛔ Filter 1's Shape selector: `Mode` (the old control's four) and the four
/// it lacked.
const FILTER1_SHAPES: &[&str] = &["Mode", "Bell", "Low shelf", "High shelf", "All pass"];

/// The slopes, in poles, in filters 2–4's Slope selector's order.
const SLOPE_POLES: [usize; 6] = [1, 2, 3, 4, 6, 8];

/// Filters 2–4's slope labels.
const SLOPE_NAMES: &[&str] = &[
    "6 dB/oct",
    "12 dB/oct",
    "18 dB/oct",
    "24 dB/oct",
    "36 dB/oct",
    "48 dB/oct",
];

/// ⛔ Filter 1's Slope selector: `Slope` (the old control's 12, 18 and 24) and
/// the three it lacked.
const FILTER1_SLOPES: &[&str] = &["Slope", "6 dB/oct", "36 dB/oct", "48 dB/oct"];

/// How many poles each of the old Slope control's settings runs.
const POLES: [usize; 3] = [2, 3, 4];

/// ⛔ Pascal's triangle to eight poles: the multimode ladder's mixing weights.
const BINOMIAL: [[f64; MAX_POLES + 1]; MAX_POLES + 1] = [
    [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [1.0, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [1.0, 3.0, 3.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [1.0, 4.0, 6.0, 4.0, 1.0, 0.0, 0.0, 0.0, 0.0],
    [1.0, 5.0, 10.0, 10.0, 5.0, 1.0, 0.0, 0.0, 0.0],
    [1.0, 6.0, 15.0, 20.0, 15.0, 6.0, 1.0, 0.0, 0.0],
    [1.0, 7.0, 21.0, 35.0, 35.0, 21.0, 7.0, 1.0, 0.0],
    [1.0, 8.0, 28.0, 56.0, 70.0, 56.0, 28.0, 8.0, 1.0],
];

/// The routings, in the Routing selector's order.
const ROUTINGS: &[&str] = &["Series", "Parallel", "Series Pairs", "Parallel Pairs"];

/// The channel splits, in the Channel Split selector's order.
const SPLITS: &[&str] = &["Stereo", "Left/Right", "Mid/Side"];

/// `Wavelyne Filter` runs at this factor. ⚠ A resonant nonlinearity is the
/// worst aliaser in the crate: without oversampling, self-oscillation at
/// 12 kHz folds a second tone into the mid range.
const EDGE_FACTOR: usize = 4;

/// ⛔ **A ladder's warped gain, solved so its self-oscillation lands on
/// `freq`** — see the module note. `poles` under three cannot self-oscillate
/// and keep the plain warp.
///
/// ⚠ `late` is how many samples the loop is late by: half a sample for the
/// state the feedback reads, and another half when the saturation is the
/// anti-aliased shaper (whose antiderivative difference reads between this
/// sample and the last). Left out, a ladder at 440 Hz sang 6 cents flat.
fn tuned_gain(freq: f64, sample_rate: f64, poles: usize, late: f64) -> f64 {
    let half = core::f64::consts::PI * freq / sample_rate;
    let warped = half.tan();
    if poles < 3 {
        return warped;
    }
    #[allow(clippy::cast_precision_loss)]
    let per_pole = ((2.0 * late) * -half + core::f64::consts::PI) / poles as f64;
    warped / per_pole.tan()
}

/// ⛔ **The feedback a ladder of `poles` needs to just self-oscillate** —
/// `1/cos(π/N)^N` (4 for four poles). Under three poles there is none.
fn self_oscillation_gain(poles: usize) -> f64 {
    if poles < 3 {
        return 2.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let per_pole = core::f64::consts::PI / poles as f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    let count = poles as i32;
    1.0 / per_pole.cos().powi(count)
}

/// ⛔ **How a ladder style saturates and feeds back** — one table, read by the ladder
/// ([`Core::ladder`]) and by the curve it draws ([`ladder_response`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Voice {
    /// The feedback round the loop.
    feedback_gain: f64,
    /// The saturator's offset (a biased style's asymmetry).
    bias: f64,
    /// How much of the passband loss the feedback costs is put back.
    compensation: f64,
    /// The saturator in the loop.
    curve: Curve,
    /// Each stage's clip, for the styles that saturate per stage.
    stage_clip: Option<f64>,
    /// The style's own push into the loop, put back down after.
    pre: f64,
}

impl Voice {
    /// ⚠ Whether its saturator is the anti-aliased one, which reads half a sample late — every
    /// unbiased style, and the old diode; a biased new style's plain curve does not.
    fn anti_aliased(&self, style: Style) -> bool {
        style == Style::Diode || self.bias == 0.0
    }
}

/// ⛔ **A ladder style's voice** at `resonance`, its self-oscillation gain `oscillation`
/// ([`self_oscillation_gain`], worked out once a block in the slot — the budget, 2026-11-15).
fn ladder_voice(style: Style, resonance: f64, oscillation: f64) -> Voice {
    let (feedback_gain, bias, compensation, curve, stage_clip, pre) = match style {
        // ⛔ The two the filter always had, at their old feedback laws —
        // the ladder's with a lift in its top fifth (`0.2·r⁸`: +0.03 at
        // 80 %, +0.2 at 100 %), so that at full resonance it SINGS rather
        // than balancing on the edge of oscillation (TASK-645).
        Style::Ladder => (
            0.2 * resonance.powi(8) + (resonance * 4.0),
            0.0,
            0.5,
            Curve::Tanh,
            None,
            1.0,
        ),
        Style::Diode => (resonance * 4.5, 0.15, 0.5, Curve::Tanh, Some(1.5), 1.0),
        Style::Overdrive => (
            resonance * oscillation * 1.05,
            0.08,
            0.5,
            Curve::Tanh,
            Some(1.2),
            3.0,
        ),
        Style::Whistle => (
            resonance * oscillation * 1.12,
            0.0,
            0.5,
            Curve::HardClip,
            None,
            1.4,
        ),
        Style::LowGrowl => (
            resonance * oscillation * 1.1,
            0.0,
            0.9,
            Curve::Cubic,
            None,
            1.6,
        ),
        Style::Wild => (
            resonance * oscillation * 1.25,
            0.2,
            0.5,
            Curve::Fold,
            Some(1.0),
            2.5,
        ),
        Style::Warm => (
            resonance * oscillation * 1.05,
            0.0,
            0.5,
            Curve::Tanh,
            None,
            2.0,
        ),
        _ => (
            resonance * oscillation * 1.02,
            0.0,
            0.5,
            Curve::Arctan,
            None,
            1.3,
        ),
    };
    Voice {
        feedback_gain,
        bias,
        compensation,
        curve,
        stage_clip,
        pre,
    }
}

/// ⛔ **How the state-variable path cascades a filter**: its poles, its two-pole sections and
/// whether a one-pole goes first (an odd slope). ⚠ The old state variable was one section
/// whatever the Slope said; the old filter keeps it so.
fn cascade(slot: &Slot) -> (usize, usize, bool) {
    let poles = if slot.legacy && slot.style == Style::StateVariable {
        2
    } else {
        slot.poles.max(1)
    };
    let pairs = (poles / 2).max(usize::from(!slot.shape.classic()));
    let odd = poles % 2 == 1 && slot.shape.classic();
    let sections = pairs.clamp(if odd { 0 } else { 1 }, MAX_POLES / 2);
    (poles, sections, odd)
}

/// ⛔ **A state-variable section's Q**: the resonance's on the last, a Butterworth pair's on the
/// others; a bell's and the shelves' width from the slope.
fn section_q(slot: &Slot, poles: usize, resonance: f64, last: bool) -> f64 {
    const WIDTH_Q: [f64; 9] = [0.4, 0.7, 1.0, 1.4, 1.4, 2.5, 2.5, 4.0, 4.0];
    if !last {
        return core::f64::consts::FRAC_1_SQRT_2;
    }
    match slot.shape {
        FilterShape::Bell | FilterShape::LowShelf | FilterShape::HighShelf => {
            WIDTH_Q[poles.min(WIDTH_Q.len() - 1)]
        }
        _ => match slot.style {
            // ⚠ The old state variable's law, kept to the bit: 0.5 to
            // 12.5.
            Style::StateVariable => 0.5 + resonance * 12.0,
            Style::Creamy => resonance * 5.5 + 0.5,
            _ => resonance * 10.0 + 0.6,
        },
    }
}

/// ⛔ How much of a ringing state variable's saturated band is added back: Creamy's softer.
fn ringing_share(style: Style) -> f64 {
    if style == Style::Creamy {
        0.15
    } else {
        0.2
    }
}

/// ⛔ **One filter's settings, resolved for a block.**
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot {
    /// Its style.
    style: Style,
    /// Its shape.
    shape: FilterShape,
    /// Its poles.
    poles: usize,
    /// ⛔ [`self_oscillation_gain`] of its poles, solved once a block rather than every
    /// oversampled sample (a `cos` and a division the new ladder styles paid per sample, for a
    /// number the Slope alone decides; the budget, 2026-11-15).
    oscillation: f64,
    /// Its frequency, in hertz, before modulation.
    freq: f64,
    /// Its resonance, `0 ..= 1`.
    resonance: f64,
    /// Its drive, a gain.
    drive: f64,
    /// Its drive character.
    character: Character,
    /// How far the source sweeps it, in octaves.
    mod_depth: f64,
    /// The left–right frequency offset, in octaves.
    offset: f64,
    /// Its output delay, in seconds.
    delay_s: f64,
    /// Its level, a gain.
    level: f64,
    /// Its pan, `-1 ..= 1`.
    pan: f64,
    /// ⚠ Whether it is exactly the old filter's path (filter 1 at its old
    /// styles, shapes and slopes).
    legacy: bool,
}

/// ⛔ **One filter's state on one channel** (at the oversampled rate).
#[derive(Clone, Debug)]
struct Core {
    /// The ladder's one-pole sections.
    ladder: [f64; MAX_POLES],
    /// The state-variable sections.
    sections: [Svf; MAX_POLES / 2],
    /// A first-order section, for the odd slopes of the state-variable styles.
    odd: f64,
    /// The saturating element in the feedback path.
    shaper: Shaper,
    /// The drive character ahead of it.
    drive: DriveStage,
    /// The output delay.
    delay: DelayLine,
    /// ⛔ The output delay's read weights, kept while the delay holds (the budget,
    /// 2026-11-15): a Delay knob that is not moving read six weights solved afresh every
    /// oversampled sample. [`DelayLine::read_kept`] is `read` to the bit.
    kernel: LagrangeKernel,
}

impl Core {
    /// An empty one.
    fn new() -> Self {
        Self {
            ladder: [0.0; MAX_POLES],
            sections: [Svf::default(); MAX_POLES / 2],
            odd: 0.0,
            shaper: Shaper::new(Curve::Tanh),
            drive: DriveStage::default(),
            delay: DelayLine::new(8),
            kernel: LagrangeKernel::new(),
        }
    }

    /// Empty.
    fn reset(&mut self) {
        self.ladder = [0.0; MAX_POLES];
        for section in &mut self.sections {
            section.reset();
        }
        self.odd = 0.0;
        self.shaper.reset();
        self.drive.reset();
        self.delay.reset();
    }

    /// ⛔⛔ **One sample through this filter** at `freq` (already modulated),
    /// at the oversampled `rate`. `input` arrives already driven.
    #[allow(clippy::too_many_lines)]
    fn process(&mut self, input: f64, slot: &Slot, freq: f64, resonance: f64, rate: f64) -> f64 {
        let freq = freq.clamp(20.0, rate * 0.45);
        let resonance = resonance.clamp(0.0, 1.0);
        let input = if slot.character == Character::Off {
            input
        } else {
            self.drive.process(input, slot.character, 1.0)
        };
        if slot.style.ladder() && slot.shape.classic() {
            return self.ladder(input, slot, freq, resonance, rate);
        }
        // ⛔ The state-variable styles, and every style's bell, shelves and
        // all-pass: a cascade of SVF sections, the resonance on the last.
        let soft = match slot.style {
            Style::Clean | Style::StateVariable => 0.0,
            Style::Creamy => 0.4,
            Style::Overdrive | Style::Wild => 2.5,
            _ => 1.2,
        };
        let driven = if soft > 0.0 {
            (input * soft).atan() / soft
        } else {
            input
        };
        let gain_db = (resonance - 0.5) * 48.0;
        let (poles, sections, odd) = cascade(slot);
        let shape = slot.shape.svf();
        let mut signal = driven;
        // ⛔ One `tan` for every section and the odd pole (TASK-655): they share the frequency,
        // and each designed its own — the same bits (`Band::warp`).
        let warped = Band::warp(freq, rate);
        if odd {
            // ⚠ A trapezoidal one-pole for the odd half-section.
            let g = warped;
            let v = (signal - self.odd) * g / (1.0 + g);
            let low = v + self.odd;
            self.odd = crate::filter::flush_denormal(low + v);
            signal = if slot.shape == FilterShape::HighPass {
                signal - low
            } else {
                low
            };
        }
        // ⛔ **The inner sections share one design** (the budget, 2026-11-15): every section
        // but the last is the shape (or, under a bell, shelf or all-pass, an all-pass) at the
        // same frequency and a Q of 1/√2, so it is designed and its integrator gains solved once
        // a sample, not once a section — three times over in a 48 dB cascade. The same
        // arithmetic, the same bits (`the_inner_sections_share_one_design_to_the_bit`).
        let inner = (sections > 1).then(|| {
            let coefficients = Band {
                shape: if slot.shape.classic() {
                    shape
                } else {
                    Shape::AllPass
                },
                freq_hz: freq,
                q: section_q(slot, poles, resonance, false),
                gain_db,
            }
            .coefficients_warped(warped);
            (coefficients, coefficients.gains())
        });
        let ringing = matches!(slot.style, Style::StateVariable | Style::Creamy);
        for at in 0..sections {
            let last = at + 1 == sections;
            let section = &mut self.sections[at];
            if let (false, Some((coefficients, gains))) = (last, inner) {
                section.set_coefficients(coefficients);
                signal = section.process_solved(signal, gains);
                continue;
            }
            section.set_coefficients(
                Band {
                    shape,
                    freq_hz: freq,
                    q: section_q(slot, poles, resonance, last),
                    gain_db,
                }
                .coefficients_warped(warped),
            );
            if ringing && slot.shape.classic() {
                // ⛔ State variable: the saturation is only in the resonance
                // path, which is what keeps it clean at low resonance and lets
                // it scream at high. Creamy: the same, softer.
                if self.shaper.curve() != Curve::Tanh {
                    self.shaper = Shaper::new(Curve::Tanh);
                }
                let Taps { low, band, high } = section.process_taps(signal);
                let share = ringing_share(slot.style);
                let resonant = self.shaper.process(band * resonance);
                signal = match slot.shape {
                    FilterShape::BandPass => band + resonant * share,
                    FilterShape::HighPass => high + resonant * share,
                    FilterShape::Notch => (low + high) + resonant * share,
                    _ => low + resonant * share,
                };
            } else {
                signal = section.process(signal);
            }
        }
        signal
    }

    /// ⛔ **The ladders**: one-poles with the feedback saturated inside the
    /// loop, in each style's way.
    fn ladder(&mut self, input: f64, slot: &Slot, freq: f64, resonance: f64, rate: f64) -> f64 {
        let poles = slot.poles.clamp(1, MAX_POLES);
        // ⚠ The one-pole is the trapezoidal form, not `y += G·(x − y)`: the
        // naive Euler update puts its corner at the wrong place — at 1 kHz near
        // 500, so a four-pole ladder set to 1 kHz was 24 dB down on its own
        // cutoff and resonance read as "did nothing".
        let voice = ladder_voice(slot.style, resonance, slot.oscillation);
        let Voice {
            feedback_gain,
            bias,
            compensation,
            curve,
            stage_clip,
            pre,
        } = voice;
        if self.shaper.curve() != curve {
            self.shaper = Shaper::new(curve);
        }
        // ⚠ The anti-aliased shaper reads half a sample late; a biased new
        // style's plain curve does not (see `fed` below).
        let anti_aliased = voice.anti_aliased(slot.style);
        let g = tuned_gain(freq, rate, poles, if anti_aliased { 1.0 } else { 0.5 });
        let one_pole = g / (1.0 + g);
        // ⚠ The style's own push, put back down, so a style is a character and
        // not a volume.
        let input = if pre > 1.0 {
            (input * pre).tanh() / pre
        } else {
            input
        };
        // ⚠ The passband loss the feedback costs is put back, which is what
        // stops a resonance knob doubling as a volume knob.
        let compensated = input * (feedback_gain * compensation + 1.0);
        let driving = feedback_gain * -self.ladder[poles - 1] + compensated;
        // ⚠ A new biased style's bias is taken back out, so silence stays
        // silence; it reads its curve directly, as the anti-aliased shaper's
        // first sample after a reset would not be its rest. The old diode keeps
        // its old path.
        let fed = if anti_aliased {
            self.shaper.process(driving + bias)
        } else {
            curve.evaluate(driving + bias) - curve.evaluate(bias)
        };
        let mut signal = fed;
        // ⚠ Every stage's output, for the multimode mixes below.
        let mut taps = [0.0_f64; MAX_POLES + 1];
        taps[0] = fed;
        for (at, stage) in self.ladder.iter_mut().take(poles).enumerate() {
            let v = (signal - *stage) * one_pole;
            let out = v + *stage;
            *stage = out + v;
            signal = out;
            if let Some(clip) = stage_clip {
                // Per-stage saturation is what a diode ladder has and a
                // transistor one does not.
                signal = signal.clamp(-clip, clip);
            }
            taps[at + 1] = signal;
        }
        if slot.legacy {
            // ⛔ The old filter's mixes, kept as they were.
            return match slot.shape {
                FilterShape::BandPass => signal - self.ladder[poles.saturating_sub(2)] * 0.5,
                FilterShape::HighPass => fed - signal,
                FilterShape::Notch => fed - 2.0 * signal,
                _ => signal,
            };
        }
        // ⛔ The other filters mix their stages the way a multimode ladder
        // does: a high pass of N poles is `Σ C(N,k)(−1)ᵏ yₖ`; a band pass is the
        // high-pass half of the stages on the low-pass half, scaled to unity at
        // its centre; the notch is the input less that band.
        let band = || {
            let half = (poles / 2).max(1);
            let mut sum = 0.0;
            for k in 0..=half {
                let sign = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
                sum += sign * BINOMIAL[half][k] * taps[(poles - half + k).min(poles)];
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
            let scale = 2.0_f64.powi(half as i32);
            sum * scale
        };
        match slot.shape {
            FilterShape::HighPass => {
                let mut sum = 0.0;
                for k in 0..=poles {
                    let sign = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
                    sum += sign * BINOMIAL[poles][k] * taps[k];
                }
                sum
            }
            FilterShape::BandPass => band(),
            FilterShape::Notch => fed - band(),
            _ => signal,
        }
    }
}

/// ⛔ **Everything `Wavelyne Filter` needs one of PER CHANNEL.**
///
/// ⚠ The modulation is deliberately NOT in here: one source sweeps both
/// channels together, which is what a filter with a stereo input does. Two
/// free-running LFOs would drift apart and turn a sweep into a phaser.
#[derive(Clone, Debug)]
struct FilterChannel {
    /// The four filters' state.
    cores: [Core; MAX_FILTERS],
    /// The old envelope follower, for the Envelope Amount control.
    follower: Follower,
    /// Oversampling, because a resonant nonlinearity aliases badly.
    oversampler: Oversampler,
    /// The dry path, delayed by the oversampler so a Mix blend is a blend.
    dry: crate::devices::DryPath,
    /// The delayed dry, captured before the wet pass overwrites the lane.
    dry_scratch: Vec<f64>,
}

/// `Wavelyne Filter` — the filter.
pub(crate) struct Filter {
    /// Its controls.
    params: Params,
    /// One set of state per channel.
    channels: [FilterChannel; CHANNELS],
    /// The rate it was prepared at.
    sample_rate: f64,
    /// ⛔ TASK-645: the shared modulation source, at the oversampled rate.
    motion: Motion,
    /// The seed the motion was last drawn from.
    seeded: Option<u64>,
    /// What the face reads.
    readings: [f32; READINGS],
}

/// `Wavelyne Filter`'s control indices, in panel order.
mod filter {
    /// Cutoff — filter 1's frequency.
    pub(super) const CUTOFF: usize = 0;
    /// Resonance — filter 1's.
    pub(super) const RESONANCE: usize = 1;
    /// Which modelled topology (filter 1's first three styles).
    pub(super) const TOPOLOGY: usize = 2;
    /// Slope (filter 1's 12, 18 and 24 dB).
    pub(super) const SLOPE: usize = 3;
    /// Low pass, band pass, high pass or notch (filter 1's).
    pub(super) const MODE: usize = 4;
    /// Drive into filter 1.
    pub(super) const DRIVE: usize = 5;
    /// How much the input's envelope moves the cutoff.
    pub(super) const ENVELOPE: usize = 6;
    /// The follower's (and the ADSR's) attack.
    pub(super) const ATTACK: usize = 7;
    /// The follower's (and the ADSR's) release.
    pub(super) const RELEASE: usize = 8;
    /// LFO rate.
    pub(super) const LFO_RATE: usize = 9;
    /// LFO shape.
    pub(super) const LFO_SHAPE: usize = 10;
    /// Dry/wet.
    pub(super) const MIX: usize = 11;
    /// ⛔ TASK-645: how many filters run.
    pub(super) const FILTER_COUNT: usize = 12;
    /// How they are joined.
    pub(super) const ROUTING: usize = 13;
    /// Every filter on both channels, or half on each side.
    pub(super) const CHANNEL_SPLIT: usize = 14;
    /// The input trim, in decibels.
    pub(super) const INPUT: usize = 15;
    /// The output trim, in decibels.
    pub(super) const OUTPUT: usize = 16;
    /// Filter 1's style beyond the topology.
    pub(super) const FILTER1_STYLE: usize = 17;
    /// Filter 1's shape beyond the mode.
    pub(super) const FILTER1_SHAPE: usize = 18;
    /// Filter 1's slope beyond the old three.
    pub(super) const FILTER1_SLOPE: usize = 19;
    /// Filter 1's drive character.
    pub(super) const FILTER1_CHARACTER: usize = 20;
    /// How far the source sweeps filter 1, in octaves.
    pub(super) const FILTER1_MOD_DEPTH: usize = 21;
    /// Filter 1's left–right offset, in octaves.
    pub(super) const FILTER1_OFFSET: usize = 22;
    /// Filter 1's output delay.
    pub(super) const FILTER1_DELAY: usize = 23;
    /// Filter 1's level.
    pub(super) const FILTER1_LEVEL: usize = 24;
    /// Filter 1's pan.
    pub(super) const FILTER1_PAN: usize = 25;
    /// What moves the filters.
    pub(super) const MOD_SOURCE: usize = 26;
    /// The front panel's one modulation amount.
    pub(super) const MOD_AMOUNT: usize = 27;
    /// The rhythm's, random source's and steps' note value.
    pub(super) const GRID: usize = 28;
    /// How many bars the rhythm runs.
    pub(super) const BARS: usize = 29;
    /// Shuffle or swing.
    pub(super) const SWING: usize = 30;
    /// The follower's and the trigger's threshold.
    pub(super) const THRESHOLD: usize = 31;
    /// How hard the follower answers.
    pub(super) const SENSITIVITY: usize = 32;
    /// The ADSR's decay.
    pub(super) const DECAY: usize = 33;
    /// The ADSR's sustain.
    pub(super) const SUSTAIN: usize = 34;
    /// How long a stepped value glides.
    pub(super) const SMOOTHING: usize = 35;
    /// What fires the trigger sources.
    pub(super) const TRIGGER_SOURCE: usize = 36;
    /// Which MIDI value.
    pub(super) const MIDI_SOURCE: usize = 37;
    /// Which controller.
    pub(super) const CC_NUMBER: usize = 38;
    /// The MIDI response's bow.
    pub(super) const RESPONSE_CURVE: usize = 39;
    /// How many steps.
    pub(super) const STEPS: usize = 40;
    /// How much of a step its glide takes.
    pub(super) const STEP_GLIDE: usize = 41;
    /// Level or transient.
    pub(super) const FOLLOWER_MODE: usize = 42;
    /// How far the source moves every resonance.
    pub(super) const RESONANCE_MOD: usize = 43;
    /// How far it moves the output level, in decibels.
    pub(super) const LEVEL_MOD: usize = 44;
    /// The right channel's modulation alike or inverted.
    pub(super) const MOD_PHASE: usize = 45;
    /// Which random draw, beside the project's seed.
    pub(super) const SEED: usize = 46;
    /// What the follower and the input trigger hear: the input or the key.
    pub(super) const KEY_SOURCE: usize = 47;
    /// The LFO Rate as it reads, or ten times faster (to 200 Hz).
    pub(super) const LFO_RANGE: usize = 48;
    /// Filter 2's first control; each of filters 2–4 has [`PER_FILTER`].
    pub(super) const FILTER2: usize = 49;
    /// How many controls each of filters 2–4 has.
    pub(super) const PER_FILTER: usize = 12;
    /// Within a filter's block: its frequency.
    pub(super) const FREQUENCY: usize = 0;
    /// Its resonance.
    pub(super) const RESONANCE_AT: usize = 1;
    /// Its style.
    pub(super) const STYLE: usize = 2;
    /// Its shape.
    pub(super) const SHAPE: usize = 3;
    /// Its slope.
    pub(super) const SLOPE_AT: usize = 4;
    /// Its drive.
    pub(super) const DRIVE_AT: usize = 5;
    /// Its drive character.
    pub(super) const CHARACTER: usize = 6;
    /// Its modulation depth.
    pub(super) const MOD_DEPTH: usize = 7;
    /// Its left–right offset.
    pub(super) const OFFSET: usize = 8;
    /// Its delay.
    pub(super) const DELAY: usize = 9;
    /// Its level.
    pub(super) const LEVEL: usize = 10;
    /// Its pan.
    pub(super) const PAN: usize = 11;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = FILTER2 + 3 * PER_FILTER;
}

/// ⛔ The appended controls' choice lists, for the roster
/// (`registry::FILTER_PARAMS`): one list, read by both.
pub(crate) mod lists {
    /// Filter 1's Style.
    pub(crate) const FILTER1_STYLES: &[&str] = super::FILTER1_STYLES;
    /// Filters 2–4's Style.
    pub(crate) const STYLES: &[&str] = super::Style::NAMES;
    /// Filter 1's Shape.
    pub(crate) const FILTER1_SHAPES: &[&str] = super::FILTER1_SHAPES;
    /// Filters 2–4's Shape.
    pub(crate) const SHAPES: &[&str] = super::FilterShape::NAMES;
    /// Filter 1's Slope.
    pub(crate) const FILTER1_SLOPES: &[&str] = super::FILTER1_SLOPES;
    /// Filters 2–4's Slope.
    pub(crate) const SLOPES: &[&str] = super::SLOPE_NAMES;
    /// The Routing.
    pub(crate) const ROUTINGS: &[&str] = super::ROUTINGS;
    /// The Channel Split.
    pub(crate) const SPLITS: &[&str] = super::SPLITS;
}

impl Filter {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: core::array::from_fn(|_| FilterChannel {
                cores: core::array::from_fn(|_| Core::new()),
                follower: Follower::new(Detection::Rms, 0.005, 0.12, 48_000.0),
                oversampler: Oversampler::new(EDGE_FACTOR, 512),
                dry: crate::devices::DryPath::default(),
                dry_scratch: Vec::new(),
            }),
            sample_rate: 48_000.0,
            motion: Motion::new(),
            seeded: None,
            readings: [0.0; READINGS],
        }
    }

    /// How many filters run.
    fn count(&self) -> usize {
        (self.params.index_at(filter::FILTER_COUNT) + 1).clamp(1, MAX_FILTERS)
    }

    /// ⛔ **Filter `which`'s settings** (0 is filter 1, the old one).
    fn slot(&self, which: usize) -> Slot {
        if which == 0 {
            let style = match self.params.index_at(filter::FILTER1_STYLE) {
                0 => match self.params.index_at(filter::TOPOLOGY) {
                    1 => Style::Diode,
                    2 => Style::StateVariable,
                    _ => Style::Ladder,
                },
                // ⚠ The appended list skips the three the Topology holds.
                index => Style::at(index + 2),
            };
            let shape = match self.params.index_at(filter::FILTER1_SHAPE) {
                0 => FilterShape::at(self.params.index_at(filter::MODE).min(3)),
                index => FilterShape::at(index + 3),
            };
            let poles = match self.params.index_at(filter::FILTER1_SLOPE) {
                0 => POLES
                    .get(self.params.index_at(filter::SLOPE))
                    .copied()
                    .unwrap_or(4),
                1 => 1,
                2 => 6,
                _ => 8,
            };
            let legacy = self.params.index_at(filter::FILTER1_STYLE) == 0
                && self.params.index_at(filter::FILTER1_SHAPE) == 0
                && self.params.index_at(filter::FILTER1_SLOPE) == 0
                && self.params.index_at(filter::FILTER1_CHARACTER) == 0;
            return Slot {
                style,
                shape,
                poles,
                oscillation: self_oscillation_gain(poles.clamp(1, MAX_POLES)),
                freq: self.params.get(filter::CUTOFF),
                resonance: self.params.get(filter::RESONANCE) / 100.0,
                drive: level::from_db(self.params.get(filter::DRIVE)),
                character: Character::at(self.params.index_at(filter::FILTER1_CHARACTER)),
                mod_depth: self.params.get(filter::FILTER1_MOD_DEPTH),
                offset: self.params.get(filter::FILTER1_OFFSET),
                delay_s: self.params.get(filter::FILTER1_DELAY) / 1_000.0,
                level: level::from_db(self.params.get(filter::FILTER1_LEVEL)),
                pan: self.params.get(filter::FILTER1_PAN) / 100.0,
                legacy,
            };
        }
        let base = filter::FILTER2 + (which - 1) * filter::PER_FILTER;
        let get = |at: usize| self.params.get(base + at);
        let index = |at: usize| self.params.index_at(base + at);
        let poles = SLOPE_POLES
            .get(index(filter::SLOPE_AT))
            .copied()
            .unwrap_or(4);
        Slot {
            style: Style::at(index(filter::STYLE)),
            shape: FilterShape::at(index(filter::SHAPE)),
            poles,
            oscillation: self_oscillation_gain(poles.clamp(1, MAX_POLES)),
            freq: get(filter::FREQUENCY),
            resonance: get(filter::RESONANCE_AT) / 100.0,
            drive: level::from_db(get(filter::DRIVE_AT)),
            character: Character::at(index(filter::CHARACTER)),
            mod_depth: get(filter::MOD_DEPTH),
            offset: get(filter::OFFSET),
            delay_s: get(filter::DELAY) / 1_000.0,
            level: level::from_db(get(filter::LEVEL)),
            pan: get(filter::PAN) / 100.0,
            legacy: false,
        }
    }

    /// ⛔ What the modulation controls say.
    fn motion_settings(&self) -> MotionSettings {
        let ms = |index: usize| self.params.get(index) / 1_000.0;
        MotionSettings {
            source: Source::at(self.params.index_at(filter::MOD_SOURCE)),
            // ⚠ The ×10 range reaches the reference's audio-rate LFO without
            // re-ranging the old Rate a project keeps.
            lfo_hz: self.params.get(filter::LFO_RATE)
                * if self.params.on(filter::LFO_RANGE) {
                    10.0
                } else {
                    1.0
                },
            wave: Wave::at(self.params.index_at(filter::LFO_SHAPE)),
            grid_beats: GRID_BEATS
                .get(self.params.index_at(filter::GRID))
                .copied()
                .unwrap_or(0.5),
            bars: self.params.index_at(filter::BARS).max(1),
            swing: self.params.get(filter::SWING) / 100.0,
            threshold_db: self.params.get(filter::THRESHOLD),
            sensitivity: self.params.get(filter::SENSITIVITY) / 100.0,
            attack_s: ms(filter::ATTACK),
            decay_s: ms(filter::DECAY),
            sustain: self.params.get(filter::SUSTAIN) / 100.0,
            release_s: ms(filter::RELEASE),
            smoothing_s: ms(filter::SMOOTHING),
            trigger: TriggerFrom::at(self.params.index_at(filter::TRIGGER_SOURCE)),
            midi: MidiValue::at(self.params.index_at(filter::MIDI_SOURCE)),
            controller: u8::try_from(self.params.index_at(filter::CC_NUMBER)).unwrap_or(1),
            curve: self.params.get(filter::RESPONSE_CURVE) / 100.0,
            steps: self.params.index_at(filter::STEPS),
            glide: self.params.get(filter::STEP_GLIDE) / 100.0,
            transient: self.params.index_at(filter::FOLLOWER_MODE) == 1,
        }
    }

    /// ⛔⛔ **One block** — `key` is the side chain the follower hears when
    /// Key Source says so.
    #[allow(clippy::too_many_lines)]
    fn run(&mut self, block: &mut Block<'_>, key: Option<[&[f64]; CHANNELS]>) {
        let count = self.count();
        let mut slots = [self.slot(0); MAX_FILTERS];
        for (which, slot) in slots.iter_mut().enumerate().take(count).skip(1) {
            *slot = self.slot(which);
        }
        let routing = self.params.index_at(filter::ROUTING);
        let split = self.params.index_at(filter::CHANNEL_SPLIT);
        let input_gain = level::from_db(self.params.get(filter::INPUT));
        let output_gain = level::from_db(self.params.get(filter::OUTPUT));
        let envelope_amount = self.params.get(filter::ENVELOPE) / 100.0;
        let mix = self.params.get(filter::MIX) / 100.0;
        let mod_amount = self.params.get(filter::MOD_AMOUNT) / 100.0;
        let resonance_mod = self.params.get(filter::RESONANCE_MOD) / 100.0;
        let level_mod = self.params.get(filter::LEVEL_MOD);
        let inverted = self.params.index_at(filter::MOD_PHASE) == 1;
        let keyed = self.params.index_at(filter::KEY_SOURCE) == 1;
        let settings = self.motion_settings();
        #[allow(clippy::cast_precision_loss)]
        let oversample_rate = self.sample_rate * EDGE_FACTOR as f64;
        // ⛔⛔ **The follower is timed for the rate it RUNS at.** It sits inside
        // the 4× kernel, one step per oversampled sample, and it used to be
        // handed the base rate — every Attack and Release on the panel was four
        // times faster than it read, and a 100 ms release let go in 25.
        for channel in &mut self.channels {
            channel.follower.set_times(
                self.params.get(filter::ATTACK) / 1_000.0,
                self.params.get(filter::RELEASE) / 1_000.0,
                oversample_rate,
            );
        }
        if self.seeded != Some(block.context.seed) {
            let variation = u64::try_from(self.params.index_at(filter::SEED)).unwrap_or(0);
            self.motion.reseed(
                block.context.seed ^ variation.wrapping_mul(0x9E37_79B9_7F4A_7C15),
                DOMAIN,
            );
            self.seeded = Some(block.context.seed);
        }
        self.motion.begin(&settings, &block.context);
        // ⚠ The per-filter delays, in oversampled samples.
        let delays: [f64; MAX_FILTERS] =
            core::array::from_fn(|which| slots[which].delay_s * oversample_rate);

        let frames = block.frames();
        let notes = block.notes;
        let [left, right] = &mut block.lanes;
        // ⛔ The dry, captured before the wet pass, delayed by the oversampler,
        // so a Mix blend is a blend and not a comb filter.
        for (lane, channel) in [&**left, &**right].into_iter().zip(&mut self.channels) {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let latency = channel.oversampler.latency_samples().round() as usize;
            channel.dry.set_delay(latency);
            for (at, sample) in lane.iter().enumerate().take(channel.dry_scratch.len()) {
                channel.dry_scratch[at] = channel.dry.tick(*sample);
            }
        }
        // ⛔ The key, when the follower hears it, as a per-frame level.
        let detector_at = |frame: usize, own: f64| -> f64 {
            match key {
                Some([key_left, key_right]) if keyed => key_left
                    .get(frame)
                    .copied()
                    .unwrap_or(0.0)
                    .abs()
                    .max(key_right.get(frame).copied().unwrap_or(0.0).abs()),
                _ => own,
            }
        };
        if input_gain != 1.0 {
            for sample in left.iter_mut().chain(right.iter_mut()) {
                *sample *= input_gain;
            }
        }

        let [first, second] = &mut self.channels;
        let motion = &mut self.motion;
        let mut next_note = 0;
        let mut loudest = 0.0_f64;
        let mut swept = slots[0].freq;
        let mut last_mod = 0.0;
        let _ = first.oversampler.run(left, |over_left| {
            let _ = second.oversampler.run(right, |over_right| {
                let length = over_left.len().min(over_right.len());
                for at in 0..length {
                    let frame = at / EDGE_FACTOR;
                    let samples = [over_left[at], over_right[at]];
                    let own = samples[0].abs().max(samples[1].abs());
                    loudest = loudest.max(own);
                    let detector = detector_at(frame, own);
                    // ⛔ One source, advanced once per (oversampled) frame.
                    let source = motion.next(&settings, detector, notes, frame, &mut next_note);
                    last_mod = source;
                    let envelopes = [
                        first.follower.process(samples[0]).min(1.0),
                        second.follower.process(samples[1]).min(1.0),
                    ];
                    // ⛔ Mid/side splits work on the sum and the difference.
                    let pair = if split == 2 {
                        [
                            (samples[0] + samples[1]) * 0.5,
                            (samples[0] - samples[1]) * 0.5,
                        ]
                    } else {
                        samples
                    };
                    let mut outputs = [[0.0_f64; CHANNELS]; MAX_FILTERS];
                    // ⚠ What the first pair made, summed (Parallel Pairs).
                    let mut first_pair = [0.0_f64; CHANNELS];
                    for which in 0..count {
                        let slot = &slots[which];
                        // ⛔ The routing: series feeds each filter the one
                        // before; parallel feeds every filter the input; the
                        // pairs join 1→2 and 3→4 (series pairs, in parallel) or
                        // 1∥2 then 3∥4 (parallel pairs, in series).
                        // ⚠ `summed`: whether this filter's output is added to
                        // another's in parallel (rather than handed on in
                        // series) — a lone filter in a pair is in series.
                        let (feed, summed) = match routing {
                            1 => (pair, true),
                            2 => (
                                if which.is_multiple_of(2) {
                                    pair
                                } else {
                                    outputs[which - 1]
                                },
                                which == 2 && count == 3,
                            ),
                            3 => (
                                if which < 2 { pair } else { first_pair },
                                which < 2 || count == 4,
                            ),
                            _ => (if which == 0 { pair } else { outputs[which - 1] }, false),
                        };
                        for channel in 0..CHANNELS {
                            // ⛔ A split: odd filters on the left (or the mid),
                            // even ones on the right (or the side). The other
                            // side passes on down a series chain, and adds
                            // nothing to a parallel sum.
                            if split != 0 && count > 1 && which % 2 != channel {
                                outputs[which][channel] = if summed { 0.0 } else { feed[channel] };
                                continue;
                            }
                            let moved = if inverted && channel == 1 {
                                -source
                            } else {
                                source
                            };
                            let side = if channel == 0 { -0.5 } else { 0.5 };
                            let envelope = envelopes[channel];
                            // ⛔ Filter 1 keeps the old law: the envelope over
                            // four octaves, the LFO over its depth (2 by
                            // default).
                            let octaves = envelope_amount * (envelope * 4.0)
                                + ((slot.mod_depth * mod_amount) * moved + (slot.offset * side));
                            let freq = (slot.freq * 2.0_f64.powf(octaves))
                                .clamp(20.0, oversample_rate * 0.45);
                            if which == 0 && channel == 0 {
                                swept = freq;
                            }
                            let resonance = resonance_mod * moved + slot.resonance;
                            let states = if channel == 0 {
                                &mut first.cores[which]
                            } else {
                                &mut second.cores[which]
                            };
                            let input = feed[channel] * slot.drive;
                            let mut out =
                                states.process(input, slot, freq, resonance, oversample_rate);
                            if delays[which] > 0.0 {
                                states.delay.write(out);
                                out = states
                                    .delay
                                    .read_kept(delays[which].max(1.0), &mut states.kernel);
                            }
                            outputs[which][channel] = out;
                        }
                        // ⛔ Level and pan, per filter. ⚠ At unity and the
                        // middle, a multiply by exactly one.
                        if slot.level != 1.0 || slot.pan != 0.0 {
                            let pan = slot.pan.clamp(-1.0, 1.0);
                            outputs[which][0] *= slot.level * (1.0 - pan.max(0.0));
                            outputs[which][1] *= slot.level * (1.0 + pan.min(0.0));
                        }
                        if routing == 3 && which < 2 {
                            first_pair[0] += outputs[which][0];
                            first_pair[1] += outputs[which][1];
                        }
                    }
                    let add = |a: [f64; CHANNELS], b: [f64; CHANNELS]| [a[0] + b[0], a[1] + b[1]];
                    let mut wet = match routing {
                        // Parallel: every filter's output, summed.
                        1 => outputs
                            .iter()
                            .take(count)
                            .fold([0.0; CHANNELS], |sum, output| add(sum, *output)),
                        // Series pairs: the end of each pair, summed.
                        2 => {
                            let first_end = outputs[1.min(count - 1)];
                            if count >= 3 {
                                add(first_end, outputs[count - 1])
                            } else {
                                first_end
                            }
                        }
                        // Parallel pairs: the second pair's sum, or the first's
                        // when there is no second.
                        3 => {
                            if count <= 2 {
                                first_pair
                            } else {
                                outputs
                                    .iter()
                                    .take(count)
                                    .skip(2)
                                    .fold([0.0; CHANNELS], |sum, output| add(sum, *output))
                            }
                        }
                        // Series: the last filter.
                        _ => outputs[count - 1],
                    };
                    if split == 2 {
                        wet = [wet[0] + wet[1], wet[0] - wet[1]];
                    }
                    if level_mod != 0.0 {
                        let gain = level::from_db(level_mod * last_mod);
                        wet[0] *= gain;
                        wet[1] *= gain;
                    }
                    over_left[at] = wet[0];
                    over_right[at] = wet[1];
                }
            });
        });

        for (lane, channel) in [&mut **left, &mut **right].into_iter().zip(&self.channels) {
            for (sample, dry) in lane.iter_mut().zip(&channel.dry_scratch).take(frames) {
                let wet = *sample * output_gain;
                *sample = mix * (wet - dry) + *dry;
            }
        }
        #[allow(clippy::cast_possible_truncation)]
        {
            self.readings[0] = last_mod as f32;
            self.readings[1] = level::to_db(loudest.max(1e-9)) as f32;
            self.readings[2] = swept as f32;
            self.readings[3] = self.motion.input_level() as f32;
        }
    }
}

// ─── The curve it draws ─────────────────────────────────────────────────────

/// ⛔ **One trapezoidal one-pole** (`v = (x − s)·G; y = v + s; s ← y + v`, `G = g/(1 + g)`) — a
/// ladder's stage and the state variable's odd section — as three transfer functions of its
/// input: what it puts out, its state as a sample begins (what a ladder's feedback reads, a
/// sample late) and its state as the sample ends (what the old band pass mixes back).
struct OnePole {
    /// `G·(1 + z⁻¹) / (1 − (1 − 2G)·z⁻¹)`.
    out: Complex,
    /// `z⁻¹·2G / (1 − (1 − 2G)·z⁻¹)`.
    before: Complex,
    /// `2G / (1 − (1 − 2G)·z⁻¹)`.
    after: Complex,
}

/// ⛔ [`OnePole`] at warped gain `g`, on the unit circle at `z_inv`.
fn one_pole(g: f64, z_inv: Complex) -> OnePole {
    let gain = g / (1.0 + g);
    let denominator = Complex::ONE - z_inv * 2.0f64.mul_add(-gain, 1.0);
    let after = Complex::new(2.0 * gain, 0.0) / denominator;
    OnePole {
        out: (Complex::ONE + z_inv) * gain / denominator,
        before: z_inv * after,
        after,
    }
}

/// ⛔ **The slope of `curve` at `x`** — what a saturator is to a quiet signal resting there. ⚠ A
/// central difference: every curve a filter style uses is smooth, or straight, where a quiet
/// signal sits.
fn slope_at(curve: Curve, x: f64) -> f64 {
    const STEP: f64 = 1e-6;
    (curve.evaluate(x + STEP) - curve.evaluate(x - STEP)) / (2.0 * STEP)
}

/// ⛔ **Where a biased, anti-aliased ladder loop rests with nothing coming in** — the old diode's.
/// ▶ Its bias goes round the loop as DC (every stage passes DC, and the feedback reads the last),
/// so the saturator does not rest at its bias but where `x = bias − feedback·f(x)`; a quiet
/// signal rides on that point, and the slope there is what the resonance meets. ⚠ `x + k·f(x)`
/// rises with `x` for every curve here, so halving the bracket finds the one point.
fn resting_point(curve: Curve, bias: f64, feedback: f64) -> f64 {
    let (mut low, mut high) = (-bias.abs() - 1.0, bias.abs() + 1.0);
    for _ in 0..80 {
        let mid = 0.5 * (low + high);
        if feedback.mul_add(curve.evaluate(mid), mid) > bias {
            high = mid;
        } else {
            low = mid;
        }
    }
    0.5 * (low + high)
}

/// The sign of term `k` of a binomial mix: `(−1)ᵏ`.
fn alternating(k: usize) -> f64 {
    if k.is_multiple_of(2) {
        1.0
    } else {
        -1.0
    }
}

/// ⛔⛔ **A LADDER'S RESPONSE TO A QUIET SIGNAL** — [`Core::ladder`], its saturators at their
/// slopes where a quiet signal rests.
///
/// The loop: `fed = shaper·(C·x − k·sₙ)`, the last stage's state `sₙ` read as the sample begins
/// (`before·outᴺ⁻¹·fed`), `C` the passband compensation; the anti-aliased shaper averages this
/// sample and the last (`(1 + z⁻¹)/2`), the half sample [`tuned_gain`] tunes for. Then the mix
/// the shape takes of the stages, the old filter's or the multimode ladder's binomial ones.
/// ⚠ The style's push (`tanh(x·p)/p`) and each stage's clip are straight through a quiet signal.
fn ladder_response(slot: &Slot, freq: f64, resonance: f64, rate: f64, z_inv: Complex) -> Complex {
    let poles = slot.poles.clamp(1, MAX_POLES);
    let voice = ladder_voice(slot.style, resonance, self_oscillation_gain(poles));
    let anti_aliased = voice.anti_aliased(slot.style);
    let g = tuned_gain(freq, rate, poles, if anti_aliased { 1.0 } else { 0.5 });
    let stage = one_pole(g, z_inv);
    let feedback = voice.feedback_gain;
    // ⚠ A biased new style takes its bias back out (`f(x + b) − f(b)`), so it rests at its bias;
    // the old diode's goes round the loop — see `resting_point`.
    let rest = if anti_aliased && voice.bias != 0.0 {
        resting_point(voice.curve, voice.bias, feedback)
    } else {
        voice.bias
    };
    let slope = slope_at(voice.curve, rest);
    let shaper = if anti_aliased {
        (Complex::ONE + z_inv) * (0.5 * slope)
    } else {
        Complex::new(slope, 0.0)
    };
    let mut powers = [Complex::ONE; MAX_POLES + 1];
    for at in 1..=poles {
        powers[at] = powers[at - 1] * stage.out;
    }
    let compensated = feedback.mul_add(voice.compensation, 1.0);
    let fed = shaper * compensated
        / (Complex::ONE + shaper * stage.before * powers[poles - 1] * feedback);
    let taps = |at: usize| fed * powers[at];
    if slot.legacy {
        // ⛔ The old filter's mixes, as `Core::ladder` keeps them.
        return match slot.shape {
            FilterShape::BandPass => {
                taps(poles) - stage.after * taps(poles.saturating_sub(2)) * 0.5
            }
            FilterShape::HighPass => fed - taps(poles),
            FilterShape::Notch => fed - taps(poles) * 2.0,
            _ => taps(poles),
        };
    }
    let band = || {
        let half = (poles / 2).max(1);
        let sum = (0..=half).fold(Complex::ZERO, |sum, k| {
            sum + taps((poles - half + k).min(poles)) * (alternating(k) * BINOMIAL[half][k])
        });
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
        let scale = 2.0_f64.powi(half as i32);
        sum * scale
    };
    match slot.shape {
        FilterShape::HighPass => (0..=poles).fold(Complex::ZERO, |sum, k| {
            sum + taps(k) * (alternating(k) * BINOMIAL[poles][k])
        }),
        FilterShape::BandPass => band(),
        FilterShape::Notch => fed - band(),
        _ => taps(poles),
    }
}

/// ⛔⛔ **THE STATE-VARIABLE PATH'S RESPONSE** — [`Core::process`]'s cascade: the odd one-pole,
/// then the sections (all-passes ahead of a bell, a shelf or an all-pass), each the
/// state-variable core's own realised response (`Band::response_at`, the EQ's). ⚠ A ringing
/// style's last section mixes its band back through the anti-aliased tanh, which a quiet signal
/// meets at a slope of one, half a sample late. ⚠ The style's soft clip ahead of it
/// (`atan(x·s)/s`) is straight through a quiet signal.
fn svf_response(
    slot: &Slot,
    freq: f64,
    resonance: f64,
    rate: f64,
    probe: f64,
    z_inv: Complex,
) -> Complex {
    let gain_db = (resonance - 0.5) * 48.0;
    let (poles, sections, odd) = cascade(slot);
    let shape = slot.shape.svf();
    let mut response = Complex::ONE;
    if odd {
        let low = one_pole((core::f64::consts::PI * freq / rate).tan(), z_inv).out;
        response = if slot.shape == FilterShape::HighPass {
            Complex::ONE - low
        } else {
            low
        };
    }
    let ringing = matches!(slot.style, Style::StateVariable | Style::Creamy);
    for at in 0..sections {
        let last = at + 1 == sections;
        let band = Band {
            shape: if last || slot.shape.classic() {
                shape
            } else {
                Shape::AllPass
            },
            freq_hz: freq,
            q: section_q(slot, poles, resonance, last),
            gain_db,
        };
        let section = if last && ringing && slot.shape.classic() {
            let tap = |shape: Shape| Band { shape, ..band }.response_at(probe, rate);
            let (low, middle, high) = (
                tap(Shape::LowPass),
                tap(Shape::BandPass),
                tap(Shape::HighPass),
            );
            let resonant = middle * (Complex::ONE + z_inv) * (0.5 * resonance);
            let direct = match slot.shape {
                FilterShape::BandPass => middle,
                FilterShape::HighPass => high,
                FilterShape::Notch => low + high,
                _ => low,
            };
            direct + resonant * ringing_share(slot.style)
        } else {
            band.response_at(probe, rate)
        };
        response = response * section;
    }
    response
}

/// ⛔ **One filter's response on one channel** at `probe` hertz — at the oversampled `rate`, its
/// own (already offset) frequency and its resonance, clamped as [`Core::process`] clamps them.
fn core_response(slot: &Slot, freq: f64, resonance: f64, rate: f64, probe: f64) -> Complex {
    let freq = freq.clamp(20.0, rate * 0.45);
    let resonance = resonance.clamp(0.0, 1.0);
    let z_inv = Complex::from_angle(-core::f64::consts::TAU * probe / rate);
    if slot.style.ladder() && slot.shape.classic() {
        ladder_response(slot, freq, resonance, rate, z_inv)
    } else {
        svf_response(slot, freq, resonance, rate, probe, z_inv)
    }
}

impl Filter {
    /// ⛔⛔ **WHAT IT DOES TO A QUIET TONE AT `freq_hz`, FED TO BOTH SIDES ALIKE** — each side's
    /// output against the tone, as complex gains: [`Self::run`]'s routing, split, delays, levels
    /// and pans, the output trim and the mix against the dry, around [`core_response`], and the
    /// oversampler's round trip (its top-octave droop; its delay is the dry path's too).
    ///
    /// ⚠ **Mirrors `run`'s routing by hand**, its feeds and its sums in complex numbers instead
    /// of samples; `the_curve_it_draws_is_the_response_it_has` holds the two together across
    /// every routing, split, delay and pan. ⚠ Every modulation source at rest (0): the LFO at
    /// its centre, the envelope and the follower at rest — and so the Resonance Mod and the
    /// Level Mod too.
    #[allow(clippy::too_many_lines)]
    fn response_at(&self, freq_hz: f64) -> [Complex; CHANNELS] {
        let count = self.count();
        let mut slots = [self.slot(0); MAX_FILTERS];
        for (which, slot) in slots.iter_mut().enumerate().take(count).skip(1) {
            *slot = self.slot(which);
        }
        let routing = self.params.index_at(filter::ROUTING);
        let split = self.params.index_at(filter::CHANNEL_SPLIT);
        let output_gain = level::from_db(self.params.get(filter::OUTPUT));
        let mix = self.params.get(filter::MIX) / 100.0;
        #[allow(clippy::cast_precision_loss)]
        let rate = self.sample_rate * EDGE_FACTOR as f64;
        // ⚠ A centred tone: in a mid/side split, a mid of one and no side.
        let pair = if split == 2 {
            [Complex::ONE, Complex::ZERO]
        } else {
            [Complex::ONE; CHANNELS]
        };
        let mut outputs = [[Complex::ZERO; CHANNELS]; MAX_FILTERS];
        let mut first_pair = [Complex::ZERO; CHANNELS];
        for which in 0..count {
            let slot = &slots[which];
            let (feed, summed) = match routing {
                1 => (pair, true),
                2 => (
                    if which.is_multiple_of(2) {
                        pair
                    } else {
                        outputs[which - 1]
                    },
                    which == 2 && count == 3,
                ),
                3 => (
                    if which < 2 { pair } else { first_pair },
                    which < 2 || count == 4,
                ),
                _ => (if which == 0 { pair } else { outputs[which - 1] }, false),
            };
            for channel in 0..CHANNELS {
                if split != 0 && count > 1 && which % 2 != channel {
                    outputs[which][channel] = if summed { Complex::ZERO } else { feed[channel] };
                    continue;
                }
                let side = if channel == 0 { -0.5 } else { 0.5 };
                let freq = (slot.freq * 2.0_f64.powf(slot.offset * side)).clamp(20.0, rate * 0.45);
                let mut out =
                    feed[channel] * core_response(slot, freq, slot.resonance, rate, freq_hz);
                // ⚠ Read back through the fifth-order Lagrange line: a pure delay to a quiet
                // tone, its interpolation's error under −45 dB at four times the rate.
                let delay = slot.delay_s * rate;
                if delay > 0.0 {
                    out = out
                        * Complex::from_angle(
                            -core::f64::consts::TAU * freq_hz / rate * delay.max(1.0),
                        );
                }
                outputs[which][channel] = out;
            }
            if slot.level != 1.0 || slot.pan != 0.0 {
                let pan = slot.pan.clamp(-1.0, 1.0);
                outputs[which][0] = outputs[which][0] * (slot.level * (1.0 - pan.max(0.0)));
                outputs[which][1] = outputs[which][1] * (slot.level * (1.0 + pan.min(0.0)));
            }
            if routing == 3 && which < 2 {
                first_pair[0] = first_pair[0] + outputs[which][0];
                first_pair[1] = first_pair[1] + outputs[which][1];
            }
        }
        let add = |a: [Complex; CHANNELS], b: [Complex; CHANNELS]| [a[0] + b[0], a[1] + b[1]];
        let mut wet = match routing {
            1 => outputs
                .iter()
                .take(count)
                .fold([Complex::ZERO; CHANNELS], |sum, output| add(sum, *output)),
            2 => {
                let first_end = outputs[1.min(count - 1)];
                if count >= 3 {
                    add(first_end, outputs[count - 1])
                } else {
                    first_end
                }
            }
            3 => {
                if count <= 2 {
                    first_pair
                } else {
                    outputs
                        .iter()
                        .take(count)
                        .skip(2)
                        .fold([Complex::ZERO; CHANNELS], |sum, output| add(sum, *output))
                }
            }
            _ => outputs[count - 1],
        };
        if split == 2 {
            wet = [wet[0] + wet[1], wet[0] - wet[1]];
        }
        let through = mix
            * output_gain
            * crate::oversample::round_trip_gain_at(EDGE_FACTOR, freq_hz, self.sample_rate);
        let dry = Complex::new(1.0 - mix, 0.0);
        [wet[0] * through + dry, wet[1] * through + dry]
    }
}

impl StockDevice for Filter {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_precision_loss)]
        let oversample_rate = sample_rate * EDGE_FACTOR as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let longest = (MAX_FILTER_DELAY_MS / 1_000.0 * oversample_rate) as usize + 8;
        for channel in &mut self.channels {
            channel.oversampler = Oversampler::new(EDGE_FACTOR, max_block.max(1));
            channel.dry.prepare(256);
            channel.dry_scratch = vec![0.0; max_block.max(1)];
            // ⛔ At the rate it RUNS — see `run`.
            channel.follower = Follower::new(Detection::Rms, 0.005, 0.12, oversample_rate);
            for core in &mut channel.cores {
                core.drive.prepare(oversample_rate);
                core.delay = DelayLine::new(longest);
                core.sections = [Svf::new(
                    Band::low_pass(1_200.0, core::f64::consts::FRAC_1_SQRT_2),
                    oversample_rate,
                ); MAX_POLES / 2];
            }
        }
        // ⛔ The source runs at the rate the cutoff is swept at.
        self.motion.prepare(oversample_rate);
        self.seeded = None;
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        if index == filter::SEED {
            self.seeded = None;
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.channels[0].oversampler.latency_samples().round() as u32;
        latency
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            for core in &mut channel.cores {
                core.reset();
            }
            channel.follower.reset();
            channel.oversampler.reset();
            channel.dry.reset();
            channel.dry_scratch.fill(0.0);
        }
        self.motion.reset();
        self.seeded = None;
    }

    fn takes_key(&self) -> bool {
        // ⛔ TASK-645: the follower and the input trigger can hear a side chain
        // (Key Source), as the multi-filter reference's can.
        true
    }

    /// ⛔ Its MIDI modulation source: its track's notes, on their frames.
    fn takes_notes(&self) -> bool {
        true
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.run(block, Some(key));
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.run(block, None);
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }

    /// ⛔⛔ **ITS CURVE: WHAT IT DOES TO A QUIET TONE AT `freq_hz`** — the M12–M14 release-window
    /// probe (2026-11-14): it declares an EQ curve and drew none, so its panel drew no curve and
    /// no live spectrum (drawn into the curve's axes).
    ///
    /// ⛔ **Its real response at its settings** ([`Filter::response_at`]): every filter's type,
    /// slope and style — the ladders with their saturators at the slope a quiet signal meets,
    /// the old diode's bias resting round its loop — its frequency and resonance, the left–right
    /// offset, the routing (series, parallel, the pairs) and the channel split, each filter's
    /// delay, level and pan, the output trim, the mix against the dry, and the oversampler's
    /// top-octave droop. ⚠ A tone fed to both sides alike, and both sides' power: the one curve a
    /// stereo device with an offset, a pan or a split draws.
    ///
    /// ⚠ **What it leaves out, and why**:
    /// - **the Drive** (each filter's, and its Character's drive stage) **and the Input trim**:
    ///   they push the saturating stages, so what they do to the level depends on how loud the
    ///   signal is, not on its frequency; the curve is each filter fed at unity. A quiet signal
    ///   is lifted by them as a plain gain, which the curve does not draw;
    /// - **the modulation**: every source at rest (the LFO at its centre, the envelope and the
    ///   follower at rest) — a sweep is not a magnitude response, and the live spectrum shows it;
    /// - **past self-oscillation** (a ladder near the top of its resonance) the loop sings at its
    ///   cutoff whatever comes in, and the linear loop's peak is what is drawn, held under
    ///   +120 dB.
    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        let [left, right] = self.response_at(freq_hz);
        let power = left.norm_sqr().mul_add(0.5, right.norm_sqr() * 0.5);
        Some(if power.is_nan() || power <= 1e-20 {
            -200.0
        } else {
            (10.0 * power.log10()).min(120.0)
        })
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        match MotionState::read(state) {
            Some(read) => {
                self.motion.take(&read);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{
        measure_latency, render, render_stereo, silence_in_silence_out, sine, GATE_RATE,
    };

    fn edge() -> Filter {
        let spec = registry::find("filter").expect("in the roster");
        let mut device = Filter::new(spec);
        device.prepare(GATE_RATE, 512);
        device
    }

    /// ⛔ **The state-variable cascade with its inner sections sharing one design is every
    /// section designed on its own, to the bit** (the budget, 2026-11-15): the Clean style
    /// (no saturation, so the cascade is all there is) at every slope, a classic shape and a
    /// bell, the frequency and resonance moving every sample as a swept filter moves them —
    /// against each section designed from its own [`Band`] and run by [`Svf::process`], as the
    /// cascade ran before.
    #[test]
    fn the_inner_sections_share_one_design_to_the_bit() {
        let rate = GATE_RATE * 4.0;
        for shape in [
            FilterShape::LowPass,
            FilterShape::HighPass,
            FilterShape::Bell,
        ] {
            for poles in SLOPE_POLES {
                let slot = Slot {
                    style: Style::Clean,
                    shape,
                    poles,
                    oscillation: self_oscillation_gain(poles),
                    freq: 1_000.0,
                    resonance: 0.5,
                    drive: 1.0,
                    character: Character::Off,
                    mod_depth: 0.0,
                    offset: 0.0,
                    delay_s: 0.0,
                    level: 1.0,
                    pan: 0.0,
                    legacy: false,
                };
                let mut core = Core::new();
                core.sections = [Svf::new(Band::low_pass(1_200.0, 0.7), rate); MAX_POLES / 2];
                let mut reference = core.sections;
                let mut odd = 0.0_f64;
                let mut noise = crate::rng::stream(5, "test/filter/inner");
                for at in 0..8_000_u32 {
                    let freq = 200.0 * (1.0 + 30.0 * f64::from(at % 211) / 211.0);
                    let resonance = f64::from(at % 89) / 89.0;
                    let x = noise.bipolar();
                    let got = core.process(x, &slot, freq, resonance, rate);
                    // The cascade as it ran before: every section its own design.
                    let classic = shape.classic();
                    let pairs = (poles / 2).max(usize::from(!classic));
                    let has_odd = poles % 2 == 1 && classic;
                    let sections = pairs.clamp(usize::from(!has_odd), MAX_POLES / 2);
                    let warped = Band::warp(freq, rate);
                    let mut signal = x;
                    if has_odd {
                        let g = warped;
                        let v = (signal - odd) * g / (1.0 + g);
                        let low = v + odd;
                        odd = crate::filter::flush_denormal(low + v);
                        signal = if shape == FilterShape::HighPass {
                            signal - low
                        } else {
                            low
                        };
                    }
                    for (index, section) in reference.iter_mut().enumerate().take(sections) {
                        let last = index + 1 == sections;
                        let (own_shape, q) = match (last, shape) {
                            (true, FilterShape::Bell) => (
                                Shape::Bell,
                                [0.4, 0.7, 1.0, 1.4, 1.4, 2.5, 2.5, 4.0, 4.0][poles],
                            ),
                            (true, FilterShape::HighPass) => {
                                (Shape::HighPass, resonance * 10.0 + 0.6)
                            }
                            (true, _) => (Shape::LowPass, resonance * 10.0 + 0.6),
                            (false, FilterShape::Bell) => {
                                (Shape::AllPass, core::f64::consts::FRAC_1_SQRT_2)
                            }
                            (false, FilterShape::HighPass) => {
                                (Shape::HighPass, core::f64::consts::FRAC_1_SQRT_2)
                            }
                            (false, _) => (Shape::LowPass, core::f64::consts::FRAC_1_SQRT_2),
                        };
                        section.set(
                            Band {
                                shape: own_shape,
                                freq_hz: freq,
                                q,
                                gain_db: (resonance - 0.5) * 48.0,
                            },
                            rate,
                        );
                        signal = section.process(signal);
                    }
                    assert_eq!(
                        got.to_bits(),
                        signal.to_bits(),
                        "{shape:?}, {poles} poles, sample {at}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("filter").expect("in the roster");
        let ids = [
            "cutoff",
            "resonance",
            "topology",
            "slope",
            "mode",
            "drive",
            "envelope",
            "attack",
            "release",
            "lfo_rate",
            "lfo_shape",
            "mix",
            "filter_count",
            "routing",
            "channel_split",
            "input",
            "output",
            "filter1_style",
            "filter1_shape",
            "filter1_slope",
            "filter1_character",
            "filter1_mod_depth",
            "filter1_offset",
            "filter1_delay",
            "filter1_level",
            "filter1_pan",
            "mod_source",
            "mod_amount",
            "grid",
            "bars",
            "swing",
            "threshold",
            "sensitivity",
            "decay",
            "sustain",
            "smoothing",
            "trigger_source",
            "midi_source",
            "cc_number",
            "response_curve",
            "steps",
            "step_glide",
            "follower_mode",
            "resonance_mod",
            "level_mod",
            "mod_phase",
            "seed",
            "key_source",
            "lfo_range",
        ];
        assert_eq!(spec.params.len(), filter::COUNT);
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
        let per = [
            "frequency",
            "resonance",
            "style",
            "shape",
            "slope",
            "drive",
            "character",
            "mod_depth",
            "offset",
            "delay",
            "level",
            "pan",
        ];
        for which in 2..=4 {
            for (at, id) in per.iter().enumerate() {
                let index = filter::FILTER2 + (which - 2) * filter::PER_FILTER + at;
                assert_eq!(
                    spec.params[index].id,
                    format!("filter{which}_{id}"),
                    "at {index}"
                );
            }
        }
        assert_eq!(filter::MIX, 11);
    }

    #[test]
    fn a_low_pass_passes_below_its_cutoff_and_not_above() {
        let through = |probe: f64| {
            let mut device = edge();
            device.set_param(filter::CUTOFF, 1_000.0);
            device.set_param(filter::RESONANCE, 0.0);
            device.set_param(filter::LFO_RATE, 0.01);
            let input = sine(probe, 0.2, 32_768, GATE_RATE);
            let output = render(&mut device, &input, 256);
            let settled = &output[16_384..];
            crate::testing::magnitude_at(settled, probe, GATE_RATE) / 0.2
        };
        let low = through(200.0);
        let high = through(8_000.0);
        assert!(low > 0.5, "it did not pass its passband: {low}");
        assert!(high < low * 0.2, "it did not stop its stopband: {high}");
    }

    #[test]
    fn resonance_lifts_the_corner_and_stays_bounded() {
        // ⛔ The saturating element inside the loop is what makes the second
        // half of this true. Without it, high resonance is an amplitude that
        // grows without limit.
        let at_corner = |resonance: f64| {
            let mut device = edge();
            device.set_param(filter::CUTOFF, 1_000.0);
            device.set_param(filter::RESONANCE, resonance);
            device.set_param(filter::LFO_RATE, 0.01);
            let input = sine(1_000.0, 0.3, 96_000, GATE_RATE);
            let output = render(&mut device, &input, 256);
            let settled = &output[48_000..];
            (
                crate::testing::magnitude_at(settled, 1_000.0, GATE_RATE),
                output.iter().fold(0.0_f64, |acc, s| acc.max(s.abs())),
            )
        };
        let (flat, _) = at_corner(0.0);
        let (resonant, peak) = at_corner(100.0);
        assert!(peak.is_finite(), "it went to infinity");
        assert!(peak < 20.0, "it rang away to {peak}");
        assert!(
            resonant > flat * 2.0,
            "resonance lifted the corner from {flat:.4} to only {resonant:.4}"
        );
    }

    #[test]
    fn two_topologies_are_not_one_device() {
        // ⛔ "Two devices in a batch turn out to be the same device → they are,
        // and one of them is wrong." Applied to one device's modes.
        let render_with = |topology: f64| {
            let mut device = edge();
            device.set_param(filter::CUTOFF, 800.0);
            device.set_param(filter::RESONANCE, 70.0);
            device.set_param(filter::DRIVE, 12.0);
            device.set_param(filter::TOPOLOGY, topology);
            device.set_param(filter::LFO_RATE, 0.01);
            let input = sine(300.0, 0.4, 32_768, GATE_RATE);
            render(&mut device, &input, 256)
        };
        let outputs: Vec<Vec<f64>> = (0..3).map(|t| render_with(f64::from(t))).collect();
        for first in 0..3 {
            for second in (first + 1)..3 {
                let difference: f64 = outputs[first][8_192..]
                    .iter()
                    .zip(&outputs[second][8_192..])
                    .map(|(a, b)| (a - b).abs())
                    .sum();
                assert!(
                    difference > 1.0,
                    "topologies {first} and {second} are the same device"
                );
            }
        }
    }

    #[test]
    fn it_declares_the_latency_its_oversampler_costs() {
        // ⛔ **Group delay is not latency, and this is where the two are told
        // apart.** A resonant low-pass at 1 kHz delays an impulse's peak by
        // about 25 samples — that is the filter's SOUND, and compensating it
        // would put the track early. What the graph must compensate is the
        // oversampler's, so the measurement is made with the filter opened
        // right up, where its own group delay is a fraction of a sample.
        let mut device = registry::build("filter", GATE_RATE, 512).expect("built");
        device.set_param(filter::CUTOFF, 20_000.0);
        device.set_param(filter::RESONANCE, 0.0);
        device.set_param(filter::LFO_RATE, 0.01);
        device.set_param(filter::DRIVE, 0.0);
        let declared = device.latency_samples() as usize;
        assert!(declared > 0, "an oversampled filter that claims to be free");
        let measured = measure_latency(device.as_mut(), 16_384).expect("it made a sound");
        assert!(
            measured.abs_diff(declared) <= 2,
            "declared {declared}, measured {measured}"
        );
    }

    #[test]
    fn the_envelope_releases_over_the_time_the_panel_says() {
        // ⛔ **The follower runs inside the 4× kernel and was timed for the
        // base rate** — every Attack and Release on the panel was four times
        // faster than it read. A 100 ms release let go in 25.
        let mut device = edge();
        device.set_param(filter::ATTACK, 1.0);
        device.set_param(filter::RELEASE, 100.0);
        let tone = sine(1_000.0, 0.5, 9_600, GATE_RATE);
        let _ = render(&mut device, &tone, 480);
        let _ = render(&mut device, &[0.0; 96], 480);
        let before = device.channels[0].follower.value();
        let _ = render(&mut device, &[0.0; 4_800], 480);
        let after = device.channels[0].follower.value();
        let ratio = after / before;
        assert!(
            (ratio - (-1.0_f64).exp()).abs() < 0.08,
            "a 100 ms release fell to {ratio:.4} of itself in 100 ms, not 1/e"
        );
    }

    #[test]
    fn it_makes_no_sound_out_of_silence() {
        assert!(silence_in_silence_out("filter"));
    }

    /// ⛔ **The frequency of `signal`**, from its first and last rising zero
    /// crossings, each placed between samples.
    fn frequency(signal: &[f64]) -> f64 {
        let mut first: Option<f64> = None;
        let mut last = 0.0;
        let mut crossings = 0_u32;
        for (at, pair) in signal.windows(2).enumerate() {
            if pair[0] < 0.0 && pair[1] >= 0.0 {
                #[allow(clippy::cast_precision_loss)]
                let when = at as f64 + pair[0] / (pair[0] - pair[1]);
                if first.is_none() {
                    first = Some(when);
                } else {
                    crossings += 1;
                }
                last = when;
            }
        }
        f64::from(crossings) * GATE_RATE / (last - first.unwrap_or(0.0)).max(1.0)
    }

    #[test]
    fn self_oscillation_tracks_pitch_within_five_cents() {
        // ⛔⛔ **TASK-645's verify.** Every self-oscillating style at full
        // resonance, struck once and left to ring: it sings at its cutoff, within
        // 5 cents, across the keyboard.
        for (style, label) in [
            (0.0, "Ladder"),
            (3.0, "Whistle"),
            (4.0, "Low Growl"),
            (6.0, "Warm"),
        ] {
            for cutoff in [110.0, 220.0, 440.0, 880.0, 1_760.0, 3_520.0] {
                let mut device = edge();
                device.set_param(filter::FILTER1_STYLE, style);
                device.set_param(filter::CUTOFF, cutoff);
                device.set_param(filter::RESONANCE, 100.0);
                device.set_param(filter::FILTER1_MOD_DEPTH, 0.0);
                device.set_param(filter::MIX, 100.0);
                let mut input = vec![0.0; 72_000];
                input[64] = 0.5;
                let out = render(&mut device, &input, 480);
                let tail = &out[36_000..];
                let loud = tail.iter().fold(0.0_f64, |m, s| m.max(s.abs()));
                assert!(loud > 0.01, "{label} at {cutoff} Hz did not ring: {loud}");
                let cents = 1_200.0 * (frequency(tail) / cutoff).log2();
                assert!(
                    cents.abs() < 5.0,
                    "{label} at {cutoff} Hz sang {cents:.2} ¢ off"
                );
            }
        }
    }

    #[test]
    fn the_eleven_styles_are_eleven_sounds() {
        let takes: Vec<Vec<f64>> = (0..Style::NAMES.len())
            .map(|style| {
                let mut device = edge();
                device.set_param(filter::FILTER_COUNT, 1.0);
                device.set_param(filter::FILTER2 + filter::STYLE, style as f64);
                device.set_param(filter::FILTER2 + filter::RESONANCE_AT, 70.0);
                device.set_param(filter::FILTER2 + filter::DRIVE_AT, 12.0);
                device.set_param(filter::FILTER2 + filter::FREQUENCY, 900.0);
                device.set_param(filter::CUTOFF, 20_000.0);
                device.set_param(filter::RESONANCE, 0.0);
                let input = sine(300.0, 0.4, 24_000, GATE_RATE);
                render(&mut device, &input, 480)
            })
            .collect();
        for first in 0..takes.len() {
            for second in (first + 1)..takes.len() {
                let difference: f64 = takes[first][8_192..]
                    .iter()
                    .zip(&takes[second][8_192..])
                    .map(|(a, b)| (a - b).abs())
                    .sum();
                assert!(
                    difference > 1.0,
                    "styles {first} and {second} are one sound"
                );
            }
        }
    }

    /// Filter 2 alone (filter 1 wide open) at `shape` and `slope`, its gain at
    /// `probe`, in decibels.
    fn second_filter_db(shape: f64, slope: f64, resonance: f64, probe: f64) -> f64 {
        let mut device = edge();
        device.set_param(filter::FILTER_COUNT, 1.0);
        device.set_param(filter::CUTOFF, 20_000.0);
        device.set_param(filter::RESONANCE, 0.0);
        device.set_param(filter::FILTER1_MOD_DEPTH, 0.0);
        device.set_param(filter::FILTER2 + filter::MOD_DEPTH, 0.0);
        device.set_param(filter::FILTER2 + filter::STYLE, 10.0);
        device.set_param(filter::FILTER2 + filter::SHAPE, shape);
        device.set_param(filter::FILTER2 + filter::SLOPE_AT, slope);
        device.set_param(filter::FILTER2 + filter::RESONANCE_AT, resonance);
        device.set_param(filter::FILTER2 + filter::FREQUENCY, 1_000.0);
        crate::testing::measure_db_at(&mut device, probe, GATE_RATE)
    }

    #[test]
    fn the_slopes_fall_at_their_rates() {
        // ⛔ 6 to 48 dB an octave: two octaves above a low pass, each slope down
        // by about its rate times two.
        for (slope, rate) in [
            (0.0, 6.0),
            (1.0, 12.0),
            (3.0, 24.0),
            (4.0, 36.0),
            (5.0, 48.0),
        ] {
            let at = second_filter_db(0.0, slope, 0.0, 4_000.0)
                - second_filter_db(0.0, slope, 0.0, 2_000.0);
            assert!(
                (at + rate).abs() < rate * 0.25,
                "{rate} dB/oct fell {at:.1} dB in an octave"
            );
        }
    }

    #[test]
    fn a_bell_and_its_shelves_take_their_gain_from_the_resonance() {
        // ⛔ On a bell and the shelves the resonance is the gain: 100 % is
        // +24 dB, 0 % is −24.
        let boost = second_filter_db(4.0, 3.0, 100.0, 1_000.0);
        let cut = second_filter_db(4.0, 3.0, 0.0, 1_000.0);
        assert!((boost - 24.0).abs() < 1.5, "the bell boosted {boost:.1} dB");
        assert!((cut + 24.0).abs() < 1.5, "the bell cut {cut:.1} dB");
        let low_shelf = second_filter_db(5.0, 3.0, 100.0, 100.0);
        let high_shelf = second_filter_db(6.0, 3.0, 100.0, 10_000.0);
        assert!(low_shelf > 20.0, "the low shelf lifted {low_shelf:.1} dB");
        assert!(
            high_shelf > 20.0,
            "the high shelf lifted {high_shelf:.1} dB"
        );
        let all_pass = second_filter_db(7.0, 3.0, 50.0, 2_000.0);
        assert!(
            all_pass.abs() < 0.5,
            "the all-pass moved the level {all_pass:.2} dB"
        );
    }

    #[test]
    fn two_filters_in_series_multiply_and_in_parallel_add() {
        // ⛔ A low pass at 500 Hz and a high pass at 4 kHz: in series they
        // cancel each other to nearly nothing; in parallel each passes its own
        // band.
        let level = |routing: f64, probe: f64| {
            let mut device = edge();
            device.set_param(filter::FILTER_COUNT, 1.0);
            device.set_param(filter::ROUTING, routing);
            device.set_param(filter::CUTOFF, 500.0);
            device.set_param(filter::RESONANCE, 0.0);
            device.set_param(filter::FILTER1_MOD_DEPTH, 0.0);
            device.set_param(filter::FILTER2 + filter::SHAPE, 2.0);
            device.set_param(filter::FILTER2 + filter::FREQUENCY, 4_000.0);
            device.set_param(filter::FILTER2 + filter::MOD_DEPTH, 0.0);
            device.set_param(filter::FILTER2 + filter::RESONANCE_AT, 0.0);
            crate::testing::measure_db_at(&mut device, probe, GATE_RATE)
        };
        assert!(level(0.0, 100.0) < -30.0, "series let the lows through");
        assert!(level(1.0, 100.0) > -3.0, "parallel lost the lows");
        assert!(level(1.0, 12_000.0) > -3.0, "parallel lost the highs");
    }

    #[test]
    fn a_left_right_split_puts_each_filter_on_its_side() {
        // ⛔ The pair split across the sides: filter 1 on the left only, filter 2
        // on the right only.
        let mut device = edge();
        device.set_param(filter::FILTER_COUNT, 1.0);
        device.set_param(filter::CHANNEL_SPLIT, 1.0);
        device.set_param(filter::CUTOFF, 300.0);
        device.set_param(filter::RESONANCE, 0.0);
        device.set_param(filter::FILTER1_MOD_DEPTH, 0.0);
        device.set_param(filter::FILTER2 + filter::FREQUENCY, 20_000.0);
        device.set_param(filter::FILTER2 + filter::MOD_DEPTH, 0.0);
        device.set_param(filter::FILTER2 + filter::RESONANCE_AT, 0.0);
        let tone = sine(5_000.0, 0.3, 24_000, GATE_RATE);
        let (left, right) = render_stereo(&mut device, &tone, &tone, 480);
        let l = crate::testing::magnitude_at(&left[12_000..], 5_000.0, GATE_RATE);
        let r = crate::testing::magnitude_at(&right[12_000..], 5_000.0, GATE_RATE);
        assert!(l < 0.01, "the left was not filtered by filter 1: {l}");
        assert!(r > 0.25, "the right was filtered by filter 1: {r}");
    }

    #[test]
    fn a_filters_delay_and_pan_reach_its_output() {
        let mut device = edge();
        device.set_param(filter::CUTOFF, 20_000.0);
        device.set_param(filter::RESONANCE, 0.0);
        device.set_param(filter::FILTER1_MOD_DEPTH, 0.0);
        device.set_param(filter::FILTER1_DELAY, 10.0);
        device.set_param(filter::FILTER1_PAN, 100.0);
        let declared = device.latency_samples() as usize;
        let mut input = vec![0.0; 4_096];
        input[64] = 1.0;
        let (left, right) = render_stereo(&mut device, &input, &input, 256);
        let peak = |signal: &[f64]| {
            signal
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .map_or(0, |(at, _)| at)
        };
        let at = peak(&right) - 64 - declared;
        assert!(at.abs_diff(480) <= 3, "the delay landed at {at}, not 480");
        let silent_left = left.iter().fold(0.0_f64, |m, s| m.max(s.abs()));
        assert!(
            silent_left < 1e-6,
            "panned right, the left still had {silent_left}"
        );
    }

    #[test]
    fn the_step_sequence_moves_the_cutoff_in_steps() {
        // ⛔ The step source: a drawn two-step pattern at a quarter note moves the
        // cutoff between two places; read from the face's sweep reading.
        let mut device = edge();
        assert!(device.load_state(br#"{"steps":[{"value":-1.0},{"value":1.0}]}"#));
        device.set_param(filter::MOD_SOURCE, 6.0);
        device.set_param(filter::STEPS, 2.0);
        device.set_param(filter::GRID, 0.0);
        let mut heard = Vec::new();
        for _ in 0..100 {
            let _ = render(&mut device, &[0.0; 480], 480);
            heard.push(device.readings[2]);
        }
        let low = heard.iter().copied().fold(f32::MAX, f32::min);
        let high = heard.iter().copied().fold(f32::MIN, f32::max);
        assert!(
            (high / low - 16.0).abs() < 0.5,
            "the steps moved {low} to {high}"
        );
    }

    #[test]
    fn a_side_chain_opens_the_follower_when_asked() {
        // ⛔ Key Source: the follower hears the side chain, not the input.
        let run = |keyed: f64| {
            let mut device = edge();
            device.set_param(filter::MOD_SOURCE, 2.0);
            device.set_param(filter::KEY_SOURCE, keyed);
            device.set_param(filter::THRESHOLD, -40.0);
            let loud = vec![0.5; 480];
            // ⚠ Blocks no longer than the device was prepared for.
            for _ in 0..10 {
                let mut left = vec![0.001; 480];
                let mut right = vec![0.001; 480];
                let mut block = Block {
                    lanes: [&mut left[..], &mut right[..]],
                    notes: &[],
                    context: crate::device::Context::default(),
                };
                device.process_keyed(&mut block, [&loud, &loud]);
            }
            device.readings[0]
        };
        assert!(run(1.0) > 0.5, "the key did not open it");
        assert!(run(0.0) < 1e-6, "the quiet input opened it");
    }

    #[test]
    fn the_rhythm_reprints_from_its_seed() {
        // ⛔ Every random movement seeded: the Random source re-renders the same.
        let take = |seed: f64| {
            let mut device = edge();
            device.set_param(filter::MOD_SOURCE, 3.0);
            device.set_param(filter::SEED, seed);
            let tone = sine(220.0, 0.3, 48_000, GATE_RATE);
            render(&mut device, &tone, 480)
        };
        assert_eq!(take(1.0), take(1.0));
        assert_ne!(take(1.0), take(2.0));
    }

    /// ⛔ **What a quiet, centred tone at `probe` comes out at**: both sides' power, in decibels
    /// against the tone — measured at −40 dBFS, where a saturating loop is linear, with the
    /// steady state's DC taken out (a biased style's) and the window a whole number of cycles
    /// ([`on_bin`]).
    fn heard_db(device: &mut Filter, probe: f64) -> f64 {
        const FRAMES: usize = 32_768;
        let amplitude = 0.01;
        let tone = sine(probe, amplitude, FRAMES, GATE_RATE);
        let (left, right) = render_stereo(device, &tone, &tone, 256);
        let level = |lane: &[f64]| {
            let settled = &lane[FRAMES / 2..];
            #[allow(clippy::cast_precision_loss)]
            let mean = settled.iter().sum::<f64>() / settled.len() as f64;
            let centred: Vec<f64> = settled.iter().map(|sample| sample - mean).collect();
            crate::testing::magnitude_at(&centred, probe, GATE_RATE) / amplitude
        };
        let (l, r) = (level(&left), level(&right));
        10.0 * (l.mul_add(l, r * r) * 0.5).max(1e-30).log10()
    }

    /// The probe nearest `hz` with a whole number of cycles in [`heard_db`]'s window.
    fn on_bin(hz: f64) -> f64 {
        let bin = GATE_RATE / 16_384.0;
        (hz / bin).round() * bin
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn the_curve_it_draws_is_the_response_it_has() {
        // ⛔⛔ **THE M12–M14 RELEASE-WINDOW PROBE** (2026-11-14): `Wavelyne Filter` declares an
        // EQ curve and drew none — it had no `curve_db_at`, so its panel drew no curve and, with
        // no curve to draw it into, no live spectrum. ⛔ The curve is the device's own response,
        // measured here against what the device does to a tone: every type, every slope, every
        // style, every routing and split, the delays, pans and levels, the mix. ⚠ Modulation
        // held still (Mod Amount 0): a curve is drawn at the controls, and a sweep is not a
        // magnitude response — the gate suite holds it still the same way.
        const PROBES: [f64; 11] = [
            50.0, 120.0, 300.0, 600.0, 1_000.0, 1_400.0, 2_200.0, 3_500.0, 6_000.0, 10_000.0,
            17_000.0,
        ];
        /// ⚠ Within this of the measurement wherever either is above [`DEEP`].
        const TOLERANCE_DB: f64 = 0.3;
        /// ⚠ Deep in a stopband or a notch both are only "very far down".
        const DEEP: f64 = -40.0;
        let f2 = |at: usize| filter::FILTER2 + at;
        let f3 = |at: usize| filter::FILTER2 + filter::PER_FILTER + at;
        let f4 = |at: usize| filter::FILTER2 + 2 * filter::PER_FILTER + at;
        let cases: Vec<(&str, Vec<(usize, f64)>)> = vec![
            ("the defaults", vec![]),
            ("a resonant ladder", vec![(filter::RESONANCE, 70.0)]),
            (
                "the ladder's band pass",
                vec![(filter::MODE, 1.0), (filter::RESONANCE, 30.0)],
            ),
            ("the ladder's high pass", vec![(filter::MODE, 2.0)]),
            (
                "the ladder's notch",
                vec![(filter::MODE, 3.0), (filter::RESONANCE, 10.0)],
            ),
            ("12 dB a octave", vec![(filter::SLOPE, 0.0)]),
            (
                "18 dB a octave, high",
                vec![(filter::SLOPE, 1.0), (filter::MODE, 2.0)],
            ),
            (
                "the diode",
                vec![(filter::TOPOLOGY, 1.0), (filter::RESONANCE, 50.0)],
            ),
            (
                "the diode's band pass",
                vec![
                    (filter::TOPOLOGY, 1.0),
                    (filter::MODE, 1.0),
                    (filter::RESONANCE, 40.0),
                ],
            ),
            (
                "the state variable",
                vec![(filter::TOPOLOGY, 2.0), (filter::RESONANCE, 50.0)],
            ),
            (
                "the state variable's band pass",
                vec![
                    (filter::TOPOLOGY, 2.0),
                    (filter::MODE, 1.0),
                    (filter::RESONANCE, 30.0),
                ],
            ),
            (
                "the state variable's high pass",
                vec![
                    (filter::TOPOLOGY, 2.0),
                    (filter::MODE, 2.0),
                    (filter::RESONANCE, 50.0),
                ],
            ),
            (
                "the state variable's notch",
                vec![(filter::TOPOLOGY, 2.0), (filter::MODE, 3.0)],
            ),
            (
                "Creamy",
                vec![(filter::FILTER1_STYLE, 1.0), (filter::RESONANCE, 50.0)],
            ),
            (
                "Overdrive",
                vec![(filter::FILTER1_STYLE, 2.0), (filter::RESONANCE, 40.0)],
            ),
            (
                "Whistle",
                vec![(filter::FILTER1_STYLE, 3.0), (filter::RESONANCE, 40.0)],
            ),
            (
                "Low Growl",
                vec![(filter::FILTER1_STYLE, 4.0), (filter::RESONANCE, 40.0)],
            ),
            (
                "Wild",
                vec![(filter::FILTER1_STYLE, 5.0), (filter::RESONANCE, 40.0)],
            ),
            (
                "Warm",
                vec![(filter::FILTER1_STYLE, 6.0), (filter::RESONANCE, 40.0)],
            ),
            (
                "Soft Warm",
                vec![(filter::FILTER1_STYLE, 7.0), (filter::RESONANCE, 40.0)],
            ),
            (
                "Clean, high",
                vec![
                    (filter::FILTER1_STYLE, 8.0),
                    (filter::MODE, 2.0),
                    (filter::RESONANCE, 60.0),
                ],
            ),
            (
                "a bell",
                vec![
                    (filter::FILTER1_SHAPE, 1.0),
                    (filter::RESONANCE, 75.0),
                    (filter::CUTOFF, 1_000.0),
                ],
            ),
            (
                "a low shelf",
                vec![(filter::FILTER1_SHAPE, 2.0), (filter::RESONANCE, 25.0)],
            ),
            (
                "a high shelf",
                vec![(filter::FILTER1_SHAPE, 3.0), (filter::RESONANCE, 80.0)],
            ),
            ("an all pass", vec![(filter::FILTER1_SHAPE, 4.0)]),
            ("6 dB a octave", vec![(filter::FILTER1_SLOPE, 1.0)]),
            (
                "6 dB a octave, high",
                vec![(filter::FILTER1_SLOPE, 1.0), (filter::MODE, 2.0)],
            ),
            (
                "36 dB a octave, high",
                vec![(filter::FILTER1_SLOPE, 2.0), (filter::MODE, 2.0)],
            ),
            (
                "48 dB a octave, band pass",
                vec![
                    (filter::FILTER1_SLOPE, 3.0),
                    (filter::MODE, 1.0),
                    (filter::RESONANCE, 30.0),
                ],
            ),
            (
                "36 dB a octave, notch",
                vec![(filter::FILTER1_SLOPE, 2.0), (filter::MODE, 3.0)],
            ),
            (
                "a 9 dB bell behind two all-passes (36 dB a octave)",
                vec![
                    (filter::TOPOLOGY, 2.0),
                    (filter::FILTER1_SHAPE, 1.0),
                    (filter::FILTER1_SLOPE, 2.0),
                    (filter::RESONANCE, 69.0),
                ],
            ),
            (
                "two in series",
                vec![
                    (filter::FILTER_COUNT, 1.0),
                    (filter::CUTOFF, 3_000.0),
                    (f2(filter::SHAPE), 2.0),
                    (f2(filter::FREQUENCY), 300.0),
                ],
            ),
            (
                "two in parallel",
                vec![
                    (filter::FILTER_COUNT, 1.0),
                    (filter::ROUTING, 1.0),
                    (filter::CUTOFF, 500.0),
                    (f2(filter::SHAPE), 2.0),
                    (f2(filter::FREQUENCY), 4_000.0),
                    (f2(filter::STYLE), 2.0),
                ],
            ),
            (
                "three in series pairs",
                vec![
                    (filter::FILTER_COUNT, 2.0),
                    (filter::ROUTING, 2.0),
                    (f2(filter::SHAPE), 2.0),
                    (f2(filter::FREQUENCY), 200.0),
                    (f3(filter::SHAPE), 1.0),
                    (f3(filter::FREQUENCY), 3_000.0),
                    (f3(filter::STYLE), 1.0),
                ],
            ),
            (
                "four in parallel pairs",
                vec![
                    (filter::FILTER_COUNT, 3.0),
                    (filter::ROUTING, 3.0),
                    (f2(filter::SHAPE), 2.0),
                    (f2(filter::FREQUENCY), 2_500.0),
                    (f3(filter::SHAPE), 4.0),
                    (f3(filter::FREQUENCY), 900.0),
                    (f3(filter::RESONANCE_AT), 70.0),
                    (f4(filter::SHAPE), 0.0),
                    (f4(filter::FREQUENCY), 7_000.0),
                    (f4(filter::SLOPE_AT), 5.0),
                    (f4(filter::STYLE), 10.0),
                ],
            ),
            (
                "split left and right",
                vec![
                    (filter::FILTER_COUNT, 1.0),
                    (filter::CHANNEL_SPLIT, 1.0),
                    (filter::CUTOFF, 400.0),
                    (f2(filter::FREQUENCY), 5_000.0),
                ],
            ),
            (
                "split mid and side, in parallel",
                vec![
                    (filter::FILTER_COUNT, 1.0),
                    (filter::ROUTING, 1.0),
                    (filter::CHANNEL_SPLIT, 2.0),
                    (filter::CUTOFF, 700.0),
                    (f2(filter::SHAPE), 2.0),
                ],
            ),
            (
                "an offset between the sides",
                vec![(filter::FILTER1_OFFSET, 1.5), (filter::RESONANCE, 40.0)],
            ),
            (
                "a level and a pan",
                vec![(filter::FILTER1_LEVEL, -6.0), (filter::FILTER1_PAN, 60.0)],
            ),
            (
                "a delayed filter beside a wide one",
                vec![
                    (filter::FILTER_COUNT, 1.0),
                    (filter::ROUTING, 1.0),
                    (filter::CUTOFF, 20_000.0),
                    (filter::RESONANCE, 0.0),
                    (filter::FILTER1_DELAY, 0.37),
                    (f2(filter::FREQUENCY), 20_000.0),
                    (f2(filter::RESONANCE_AT), 0.0),
                    (f2(filter::LEVEL), -3.0),
                ],
            ),
            (
                "half wet, the output down",
                vec![
                    (filter::MIX, 50.0),
                    (filter::OUTPUT, -6.0),
                    (filter::RESONANCE, 60.0),
                ],
            ),
        ];
        let mut compared = 0_usize;
        for (name, settings) in &cases {
            let build = || {
                let mut device = edge();
                device.set_param(filter::MOD_AMOUNT, 0.0);
                for (index, value) in settings {
                    device.set_param(*index, *value);
                }
                device
            };
            let drawn_by = build();
            for probe in PROBES.map(on_bin) {
                let Some(drawn) = drawn_by.curve_db_at(probe) else {
                    panic!("⛔ {name}: Wavelyne Filter draws no curve");
                };
                let heard = heard_db(&mut build(), probe);
                if drawn < DEEP && heard < DEEP {
                    continue;
                }
                assert!(
                    (drawn - heard).abs() < TOLERANCE_DB,
                    "⛔ {name} at {probe:.0} Hz: draws {drawn:.2} dB and does {heard:.2} dB"
                );
                compared += 1;
            }
        }
        // ⚠ The presence half: a curve that was deep everywhere would compare nothing.
        assert!(compared > 250, "only {compared} points were compared");
    }
}
