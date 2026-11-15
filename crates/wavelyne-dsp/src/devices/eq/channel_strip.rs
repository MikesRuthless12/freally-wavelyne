//! ⛔⛔ **`Wavelyne Channel Strip`** — M12's TASK-629: the console channel strips of two eras,
//! the class-A preamp and inductor EQ, the proportional-Q discrete EQ and a newer free-range
//! strip, every one described by behaviour (no console, maker or product is named here or on
//! its panel).
//!
//! ## The strip
//!
//! Input trim and polarity → **the console** (its own flat colour, its drive, noise and
//! crosstalk) → **five sections in any of their 120 orders** (`Section Order`: the filters, the
//! EQ, the dynamics, the two dynamic bands, the saturation; the console default is dynamics,
//! then the filters and the EQ) → the output → the monitor.
//!
//! - **The EQ families.** *Plain* is the strip every project saved before M12 has, on the
//!   studio's EQ (TASK-411). *Early Console*: outer bands switch shelf to bell, the bell's width
//!   set by its frequency, ±16.5 dB as shelves; mids whose gain range grows as Q narrows (±15 to
//!   ±18 dB). *Late Console*: proportional Q (wide at small gains, narrowing as gain rises),
//!   shelves with a slight overshoot at their corner, ±17 dB; mids ±15 to ±20 dB. *Proportional*
//!   (the discrete op-amp EQ): seven switched frequencies a band, ±12 dB in the hardware's
//!   steps, proportional Q with boost and cut mirror images. *Proportional 3-Band*: five switched
//!   frequencies a band and its fixed 50 Hz–15 kHz band-pass. *Class A*: the inductor EQ's
//!   stepped low shelf, broad mid peak on six stepped centres from 360 Hz to 7.2 kHz (on either
//!   mid row: the low mid's knob reaches the lower centres, the high mid's the upper) and fixed
//!   12 kHz shelf, its stepped 18 dB/oct high-pass.
//!   *Free*: every band anywhere, the outer bands a shelf, a resonant shelf or a bell with their
//!   own Q. *Graphic*: ten octave bands with proportional width.
//! - **The filters**: a high-pass at 6, 12, 18 or a resonant 24 dB/oct with an optional low
//!   resonance lift, a low-pass the same, each off at its end stop.
//! - **The dynamics**, on the one gain computer (`dynamics::gain_reduction_db`, never a second):
//!   a compressor of six characters (clean feed-forward, a coloured feedback one, an optical
//!   one with its program-dependent release, a soft knee, the earlier and the later console's
//!   VCA voicings), program-dependent or fast attack, a single, dual or program-dependent
//!   release, auto make-up from threshold and ratio, a parallel mix; an expander that switches
//!   to a gate, with a floor, hysteresis and an invert that plays what it would take away; key
//!   filters for each; the filters or the whole EQ moved into the key; the external key; a key
//!   listen; stereo, dual or mid/side detection.
//! - **Two dynamic bands**: a low shelf, bell, notch or high shelf cut by as much as its range
//!   while its own band is over its threshold.
//! - **Saturation**: odd, even, a clipper or a crush, by amount, placed anywhere.
//! - **The console** (off is today's strip): four console colours of ours and a bus stage, the
//!   drive (more level, less headroom, the gain handed back), a mic input that cuts the headroom
//!   further, the harmonic distortion's level, noise that a preamp's gain raises, and
//!   crosstalk — every one of them moved per channel by the channel's seed.
//!
//! ## ⛔ D5 — the per-channel variation is seeded offsets on the strip's OWN settings
//!
//! Brainworx's US 10,725,727 B2 claims a circuit model listing its components, each with a
//! tolerance, from which random working values are drawn. **This draws nothing of the kind.**
//! From the channel's seed (`Console Channel` and the side), it draws once a small set of
//! offsets to the strip's own curve and stage settings: each band's gain ±0.15 dB, frequency
//! ±1.5 % and Q ±3 %; the console colour's two sections the same; the drive curve's odd and
//! even depth ±10 %; the noise floor ±1 dB and its tilt; the crosstalk ±2 dB. The same channel
//! is the same on every run and render (`the_seeded_variation_is_identical_across_runs`); a
//! different channel number is a different channel, and `Matched Pair` gives both sides one.

use super::{band, channel_strip, core_settings, proportional_q, Core};
use crate::device::{identity_seed, Block, Context, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::console::{Console, ConsoleSettings, Offset, Variation, NO_OFFSET};
use crate::devices::dynamics::gain_reduction_db;
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{flush_denormal, Band, Coefficients, DcBlocker, SectionBank, Svf};
use crate::level;
use crate::rng;
use crate::shaper::{Curve, Shaper};
use wavelyne_studio::eq::{response_db, EqKind, EqSettings};
use wavelyne_studio::Processor;

// `Wavelyne Channel Strip`'s control indices, in panel order.
/// High pass corner.
pub(super) const HIGH_PASS: usize = 0;
/// Low shelf gain.
pub(super) const LOW_GAIN: usize = 1;
/// Low shelf frequency.
pub(super) const LOW_FREQ: usize = 2;
/// Low mid gain.
pub(super) const LOW_MID_GAIN: usize = 3;
/// Low mid frequency.
pub(super) const LOW_MID_FREQ: usize = 4;
/// High mid gain.
pub(super) const HIGH_MID_GAIN: usize = 5;
/// High mid frequency.
pub(super) const HIGH_MID_FREQ: usize = 6;
/// Shared mid Q.
pub(super) const MID_Q: usize = 7;
/// High shelf gain.
pub(super) const HIGH_GAIN: usize = 8;
/// High shelf frequency.
pub(super) const HIGH_FREQ: usize = 9;
/// Output.
pub(super) const OUTPUT: usize = 10;
// ── M12's TASK-629, appended ──
/// Which EQ family.
pub(super) const EQ_FAMILY: usize = 11;
/// The low band: shelf, bell or resonant shelf.
pub(super) const LOW_SHAPE: usize = 12;
/// The high band: shelf, bell or resonant shelf.
pub(super) const HIGH_SHAPE: usize = 13;
/// The outer bands' Q (Free).
pub(super) const OUTER_Q: usize = 14;
/// Whether the high mid has its own Q.
pub(super) const SPLIT_Q: usize = 15;
/// The high mid's own Q.
pub(super) const HIGH_MID_Q: usize = 16;
/// The low mid's range: normal or a third.
pub(super) const LOW_MID_RANGE: usize = 17;
/// The high mid's range: normal or three times.
pub(super) const HIGH_MID_RANGE: usize = 18;
/// The first of the ten graphic bands.
pub(super) const GRAPHIC: usize = 19;
/// The EQ on both channels, the mid or the side.
pub(super) const EQ_CHANNELS: usize = 29;
/// The high-pass's slope.
pub(super) const HP_SLOPE: usize = 30;
/// The low-pass, Hz (off at its maximum).
pub(super) const LOW_PASS: usize = 31;
/// The low-pass's slope.
pub(super) const LP_SLOPE: usize = 32;
/// The 24 dB/oct filters' resonance.
pub(super) const FILTER_RESONANCE: usize = 33;
/// The high-pass's low resonance lift.
pub(super) const LOW_RESONANCE: usize = 34;
/// The five sections' order, a permutation's number.
pub(super) const SECTION_ORDER: usize = 35;
/// The filters, or the EQ and the filters, moved into the dynamics' key.
pub(super) const EQ_TO_KEY: usize = 36;
/// The compressor on or off.
pub(super) const COMP_ON: usize = 37;
/// Its character.
pub(super) const COMP_CHARACTER: usize = 38;
/// Its threshold, dB.
pub(super) const COMP_THRESHOLD: usize = 39;
/// Its ratio (the top is limiting).
pub(super) const COMP_RATIO: usize = 40;
/// Manual, program-dependent or fast attack.
pub(super) const COMP_ATTACK_MODE: usize = 41;
/// Its attack, ms.
pub(super) const COMP_ATTACK: usize = 42;
/// Single, dual or program-dependent release.
pub(super) const COMP_RELEASE_MODE: usize = 43;
/// Its release, ms.
pub(super) const COMP_RELEASE: usize = 44;
/// Auto make-up from threshold and ratio.
pub(super) const COMP_AUTO_MAKEUP: usize = 45;
/// Its output, dB.
pub(super) const COMP_OUTPUT: usize = 46;
/// Its parallel mix, %.
pub(super) const COMP_MIX: usize = 47;
/// Its key's high-pass, Hz (off at its minimum).
pub(super) const COMP_KEY_HP: usize = 48;
/// Its key's low shelf, dB.
pub(super) const COMP_KEY_SHELF: usize = 49;
/// Its key's shelf frequency.
pub(super) const COMP_KEY_SHELF_FREQ: usize = 50;
/// Its key's bell, dB.
pub(super) const COMP_KEY_BELL: usize = 51;
/// Its key's bell frequency.
pub(super) const COMP_KEY_BELL_FREQ: usize = 52;
/// The expander/gate on or off.
pub(super) const GATE_ON: usize = 53;
/// Expander or gate.
pub(super) const GATE_MODE: usize = 54;
/// Its threshold, dB.
pub(super) const GATE_THRESHOLD: usize = 55;
/// Its range (the floor), dB.
pub(super) const GATE_RANGE: usize = 56;
/// Its hysteresis, dB.
pub(super) const GATE_HYSTERESIS: usize = 57;
/// Its attack, ms.
pub(super) const GATE_ATTACK: usize = 58;
/// Its release, ms.
pub(super) const GATE_RELEASE: usize = 59;
/// What it would take away, played instead.
pub(super) const GATE_INVERT: usize = 60;
/// Its key's high-pass, Hz.
pub(super) const GATE_KEY_HP: usize = 61;
/// Its key's low-pass, Hz.
pub(super) const GATE_KEY_LP: usize = 62;
/// Stereo, dual or mid/side detection.
pub(super) const DYN_STEREO: usize = 63;
/// The external key in place of the strip's own signal.
pub(super) const EXTERNAL_KEY: usize = 64;
/// Listen to a key: off, the compressor's or the gate's.
pub(super) const KEY_LISTEN: usize = 65;
/// The first dynamic band's six controls (on, shape, frequency, Q, threshold, range).
pub(super) const DYN1: usize = 66;
/// The second's.
pub(super) const DYN2: usize = 72;
/// The dynamic bands' output, dB.
pub(super) const DYN_OUTPUT: usize = 78;
/// The saturation's character.
pub(super) const SAT_CHARACTER: usize = 79;
/// The saturation's amount, % (off at nothing).
pub(super) const SAT_AMOUNT: usize = 80;
/// The console colour (off is today's strip).
pub(super) const CONSOLE: usize = 81;
/// Channel or bus.
pub(super) const CONSOLE_STAGE: usize = 82;
/// The console's drive, dB.
pub(super) const DRIVE: usize = 83;
/// The mic input: less headroom.
pub(super) const MIC_INPUT: usize = 84;
/// The console's harmonic distortion at its nominal level, dB.
pub(super) const THD: usize = 85;
/// The console's noise on or off.
pub(super) const HISS: usize = 86;
/// The preamp's gain, raising the noise.
pub(super) const PREAMP_GAIN: usize = 87;
/// Crosstalk on or off.
pub(super) const CROSSTALK: usize = 88;
/// The channel's number: its seed.
pub(super) const CONSOLE_CHANNEL: usize = 89;
/// Both sides one channel.
pub(super) const MATCHED_PAIR: usize = 90;
/// The input trim, dB.
pub(super) const INPUT_TRIM: usize = 91;
/// Polarity invert.
pub(super) const POLARITY: usize = 92;
/// What the output plays: stereo, mono, left, right, mid or side.
pub(super) const MONITOR: usize = 93;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MONITOR + 1;

/// ⛔ What [`StockDevice::readings`] hands the face (its meters): the input's and the output's
/// peaks (dBFS, held and falling), the compressor's and the gate's reduction and each dynamic
/// band's (dB, at most zero).
pub(crate) mod reading {
    /// The input's peak.
    pub(crate) const INPUT: usize = 0;
    /// The output's peak.
    pub(crate) const OUTPUT: usize = 1;
    /// The compressor's reduction.
    pub(crate) const COMPRESSOR: usize = 2;
    /// The gate's reduction.
    pub(crate) const GATE: usize = 3;
    /// The first dynamic band's reduction.
    pub(crate) const BAND_1: usize = 4;
    /// The second's.
    pub(crate) const BAND_2: usize = 5;
}

// ─── The sections ────────────────────────────────────────────────────────────

/// The filters.
const FILTERS: usize = 0;
/// The EQ.
const EQ: usize = 1;
/// The compressor and the expander/gate.
const DYNAMICS: usize = 2;
/// The two dynamic bands.
const DYN_BANDS: usize = 3;
/// The saturation.
const SATURATION: usize = 4;
/// How many movable sections.
const SECTIONS: usize = 5;

/// ⛔ **The order a `Section Order` number names** — the permutation of the five sections with
/// that Lehmer number (0 … 119): its digits, each a factorial base, pick the next section from
/// those left. 48 is dynamics, filters, EQ, dynamic bands, saturation.
fn order_of(number: f64) -> [usize; SECTIONS] {
    const FACTORIALS: [usize; SECTIONS] = [24, 6, 2, 1, 1];
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let mut code = (number.round().max(0.0) as usize) % 120;
    let mut pool = [FILTERS, EQ, DYNAMICS, DYN_BANDS, SATURATION];
    let mut left = SECTIONS;
    let mut out = [0; SECTIONS];
    for (at, factorial) in FACTORIALS.iter().enumerate() {
        let pick = (code / factorial).min(left - 1);
        code %= factorial;
        out[at] = pool[pick];
        for i in pick..left - 1 {
            pool[i] = pool[i + 1];
        }
        left -= 1;
    }
    out
}

// ─── The families' switched frequencies and steps ───────────────────────────

/// The proportional four-band EQ's seven switched frequencies per band.
const PROPORTIONAL_HZ: [[f64; 7]; 4] = [
    [30.0, 40.0, 50.0, 100.0, 200.0, 300.0, 400.0],
    [75.0, 150.0, 180.0, 240.0, 500.0, 700.0, 1_000.0],
    [
        800.0, 1_500.0, 3_000.0, 5_000.0, 8_000.0, 10_000.0, 12_500.0,
    ],
    [
        2_500.0, 5_000.0, 7_000.0, 10_000.0, 12_500.0, 15_000.0, 20_000.0,
    ],
];
/// The proportional three-band EQ's five per band: low, mid, high.
const THREE_BAND_HZ: [[f64; 5]; 3] = [
    [50.0, 100.0, 200.0, 300.0, 400.0],
    [400.0, 800.0, 1_500.0, 3_000.0, 5_000.0],
    [5_000.0, 7_000.0, 10_000.0, 12_500.0, 15_000.0],
];
/// The proportional EQs' gain steps, either way, dB.
const PROPORTIONAL_STEPS: [f64; 6] = [0.0, 2.0, 4.0, 6.0, 9.0, 12.0];
/// The class-A inductor EQ's low shelf corners.
const CLASS_A_LOW_HZ: [f64; 4] = [35.0, 60.0, 110.0, 220.0];
/// Its mid peak's centres, on either mid row: the low mid's knob reaches the first three, the
/// high mid's the last five.
const CLASS_A_MID_HZ: [f64; 6] = [360.0, 700.0, 1_600.0, 3_200.0, 4_800.0, 7_200.0];
/// Its fixed high shelf.
const CLASS_A_HIGH_HZ: f64 = 12_000.0;
/// Its stepped high-pass corners.
const CLASS_A_HP_HZ: [f64; 4] = [50.0, 80.0, 160.0, 300.0];
/// The graphic's ten octave centres.
const GRAPHIC_HZ: [f64; 10] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];
/// The late console's shelves' Q: a slight overshoot at the corner.
const LATE_SHELF_Q: f64 = 1.0;
/// A plain shelf's and a flat filter's Q.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;
/// ⛔ How many console channels there are (`Console Channel`'s top), the ones Auto picks among.
const CONSOLE_CHANNELS: u64 = 96;

/// `list`'s entry nearest `hz`, by ratio.
fn snap(list: &[f64], hz: f64) -> f64 {
    let mut best = list[0];
    for candidate in list {
        if (candidate / hz).ln().abs() < (best / hz).ln().abs() {
            best = *candidate;
        }
    }
    best
}

/// ⛔ **The proportional EQs' gain, on their steps**: the knob's ±18 read as ±12 and put on the
/// nearest of 0, 2, 4, 6, 9 and 12, either way.
fn proportional_step(knob_db: f64) -> f64 {
    let wanted = (knob_db * 12.0 / 18.0).abs();
    let mut best = 0.0_f64;
    for step in PROPORTIONAL_STEPS {
        if (step - wanted).abs() < (best - wanted).abs() {
            best = step;
        }
    }
    best.copysign(knob_db)
}

/// ⛔ **The early console's mid gain range**: ±15 dB at the widest Q to ±18 at the narrowest
/// (3.5), the knob's ±18 scaled to it.
fn early_mid_gain(knob_db: f64, q: f64) -> f64 {
    knob_db * (15.0 + 3.0 * ((q - 0.1) / 3.4).clamp(0.0, 1.0)) / 18.0
}

/// The late console's: ±15 at the widest to ±20 at the narrowest.
fn late_mid_gain(knob_db: f64, q: f64) -> f64 {
    knob_db * (15.0 + 5.0 * ((q - 0.1) / 3.4).clamp(0.0, 1.0)) / 18.0
}

/// ⛔ **The early console's outer bell: its width set by its frequency**, not by the user —
/// broad low down, narrower as it rises.
fn early_bell_q(hz: f64) -> f64 {
    (0.6 + 0.25 * (hz / 30.0).max(1.0).log2()).min(1.6)
}

/// The compressor's per-channel state.
#[derive(Clone, Copy, Debug)]
struct CompState {
    follower: Follower,
    /// The reduction now, dB (≤ 0).
    gr_db: f64,
    /// How long it has been compressing, 0 … 1 (the program-dependent release's memory).
    held: f64,
    /// The last output's level, for the feedback characters.
    last_out: f64,
}

impl CompState {
    fn new(sample_rate: f64) -> Self {
        Self {
            follower: Follower::new(Detection::Hybrid, 0.0005, 0.01, sample_rate),
            gr_db: 0.0,
            held: 0.0,
            last_out: 0.0,
        }
    }
}

/// The expander/gate's per-channel state.
#[derive(Clone, Copy, Debug)]
struct GateState {
    follower: Follower,
    open: bool,
    /// The gain now, dB (≤ 0).
    gain_db: f64,
}

impl GateState {
    fn new(sample_rate: f64) -> Self {
        Self {
            follower: Follower::new(Detection::Peak, 0.0001, 0.01, sample_rate),
            open: false,
            gain_db: 0.0,
        }
    }
}

/// One dynamic band's per-channel state.
#[derive(Clone, Copy, Debug, Default)]
struct BandState {
    /// The band itself, on the audio.
    filter: Svf,
    /// The same band, on the key.
    detect: Svf,
    /// Its level, linear.
    level: f64,
    /// Its reduction now, dB (≤ 0).
    gr_db: f64,
}

/// What each dynamic band is set to this block.
#[derive(Clone, Copy, Debug, Default)]
struct BandDesign {
    on: bool,
    coefficients: Coefficients,
    threshold_db: f64,
    range_db: f64,
}

/// What every section asks this block — read once per block, never per sample.
#[derive(Clone, Copy, Debug)]
struct Plan {
    order: [usize; SECTIONS],
    eq_to_key: usize,
    family: usize,
    eq_channels: usize,
    comp_on: bool,
    gate_on: bool,
    listen: usize,
    stereo: usize,
    external: bool,
    bands_on: bool,
    sat: f64,
    sat_character: usize,
    console: usize,
    monitor: usize,
    polarity: bool,
}

/// The compressor's settings this block.
#[derive(Clone, Copy, Debug)]
struct CompPlan {
    threshold: f64,
    ratio: f64,
    knee: f64,
    feedback: bool,
    attack: f64,
    attack_mode: usize,
    release: f64,
    slow_release: f64,
    program_release: bool,
    makeup: f64,
    mix: f64,
    colour: bool,
}

/// The gate's settings this block.
#[derive(Clone, Copy, Debug)]
struct GatePlan {
    threshold: f64,
    hysteresis: f64,
    ratio: f64,
    range: f64,
    attack: f64,
    release: f64,
    invert: bool,
}

/// `Wavelyne Channel Strip` — the console channel strip (TASK-629).
pub(crate) struct ChannelStrip {
    /// Its controls.
    params: Params,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// Bumped by every control move; a block redesigns only after one.
    generation: u64,
    designed: u64,
    /// ⛔ The studio's EQ — the Plain family's four bands (TASK-411) — and its copy for the key.
    core: Core,
    key_core: Core,
    plain: EqSettings,
    /// The filters (up to four sections) and the other families' bands (up to ten), each per
    /// channel; and their copies for the key.
    filters: SectionBank<4>,
    bands: SectionBank<10>,
    key_filters: SectionBank<4>,
    key_bands: SectionBank<10>,
    /// The compressor's key filters (a high-pass, a low shelf, a bell) and the gate's (a
    /// high-pass, a low-pass).
    comp_key: SectionBank<3>,
    gate_key: SectionBank<2>,
    comp: [CompState; CHANNELS],
    gate: [GateState; CHANNELS],
    band_state: [[BandState; 2]; CHANNELS],
    band_design: [BandDesign; 2],
    band_env: (f64, f64, f64, f64),
    /// The saturation, per channel.
    sat: [Shaper; CHANNELS],
    sat_dc: [DcBlocker; CHANNELS],
    /// ⛔ **The console drive** — the one in the product (`devices::console`).
    console: Console,
    /// ⛔ **Who this instance is** (`StockDevice::set_identity`, folded to 64 bits): the
    /// channel `Console Channel`'s Auto picks, so two strips never match. `None` until the
    /// engine names it (a preview, a test): channel 1.
    identity: Option<u64>,
    /// The input trim, the output and the dynamic bands' output, smoothed.
    input: Smoothed,
    output: Smoothed,
    band_output: Smoothed,
    /// The key and what a key listen plays, per channel, and a spare lane. ⚠ Allocated in
    /// `prepare`; a longer block is run in pieces of this length.
    key: [Vec<f64>; CHANNELS],
    listen: [Vec<f64>; CHANNELS],
    spare: Vec<f64>,
    /// The meters.
    in_peak: f64,
    out_peak: f64,
    comp_gr: f64,
    gate_gr: f64,
    band_gr: [f64; 2],
}

impl ChannelStrip {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut strip = Self {
            params: Params::new(spec),
            sample_rate: 48_000.0,
            generation: 0,
            designed: u64::MAX,
            core: Core::new(48_000.0, 512),
            key_core: Core::new(48_000.0, 512),
            plain: EqSettings::default(),
            filters: SectionBank::default(),
            bands: SectionBank::default(),
            key_filters: SectionBank::default(),
            key_bands: SectionBank::default(),
            comp_key: SectionBank::default(),
            gate_key: SectionBank::default(),
            comp: [CompState::new(48_000.0); CHANNELS],
            gate: [GateState::new(48_000.0); CHANNELS],
            band_state: [[BandState::default(); 2]; CHANNELS],
            band_design: [BandDesign::default(); 2],
            band_env: (0.0, 0.0, 0.0, 0.0),
            sat: [Shaper::new(Curve::Tanh); CHANNELS],
            sat_dc: [DcBlocker::default(); CHANNELS],
            console: Console::new(["fx/channel_strip/noise/l", "fx/channel_strip/noise/r"]),
            identity: None,
            input: Smoothed::glide(1.0),
            output: Smoothed::glide(1.0),
            band_output: Smoothed::glide(1.0),
            key: [Vec::new(), Vec::new()],
            listen: [Vec::new(), Vec::new()],
            spare: Vec::new(),
            in_peak: 0.0,
            out_peak: 0.0,
            comp_gr: 0.0,
            gate_gr: 0.0,
            band_gr: [0.0; 2],
        };
        strip.redesign();
        strip
    }

    fn family(&self) -> usize {
        self.params.index_at(channel_strip::EQ_FAMILY)
    }

    /// ⛔ **The Plain family's four bands, as the studio's core takes them** — today's strip
    /// (the high-pass now the filters section's, with every other slope beside it).
    fn plain_settings(&self) -> EqSettings {
        let p = &self.params;
        let q = p.get(channel_strip::MID_Q);
        let high_mid_q = if p.on(channel_strip::SPLIT_Q) {
            p.get(channel_strip::HIGH_MID_Q)
        } else {
            q
        };
        let outer = |shape: usize, shelf: EqKind| -> (EqKind, f64) {
            match shape {
                1 => (EqKind::Bell, FLAT_Q),
                2 => (shelf, p.get(channel_strip::OUTER_Q)),
                _ => (shelf, FLAT_Q),
            }
        };
        let (low_kind, low_q) = outer(p.index_at(channel_strip::LOW_SHAPE), EqKind::LowShelf);
        let (high_kind, high_q) = outer(p.index_at(channel_strip::HIGH_SHAPE), EqKind::HighShelf);
        core_settings(
            &[
                band(
                    low_kind,
                    p.get(channel_strip::LOW_FREQ),
                    p.get(channel_strip::LOW_GAIN),
                    low_q,
                ),
                band(
                    EqKind::Bell,
                    self.low_mid_hz(),
                    p.get(channel_strip::LOW_MID_GAIN),
                    q,
                ),
                band(
                    EqKind::Bell,
                    self.high_mid_hz(),
                    p.get(channel_strip::HIGH_MID_GAIN),
                    high_mid_q,
                ),
                band(
                    high_kind,
                    p.get(channel_strip::HIGH_FREQ),
                    p.get(channel_strip::HIGH_GAIN),
                    high_q,
                ),
            ],
            0.0,
        )
    }

    /// The low mid's frequency, a third of it on its ÷3 range.
    fn low_mid_hz(&self) -> f64 {
        let hz = self.params.get(channel_strip::LOW_MID_FREQ);
        if self.params.index_at(channel_strip::LOW_MID_RANGE) == 1 {
            hz / 3.0
        } else {
            hz
        }
    }

    /// The high mid's, three times it on its ×3 range (held under Nyquist).
    fn high_mid_hz(&self) -> f64 {
        let hz = self.params.get(channel_strip::HIGH_MID_FREQ);
        if self.params.index_at(channel_strip::HIGH_MID_RANGE) == 1 {
            (hz * 3.0).min(self.sample_rate * 0.45)
        } else {
            hz
        }
    }

    /// ⛔ **The filters' sections**: the high-pass at its slope (with the low resonance lift on
    /// its last section), the low-pass at its own; each off at its end stop. The class-A family
    /// steps the high-pass to its four corners at 18 dB/oct.
    fn filter_designs(&self) -> [Option<Coefficients>; 4] {
        let p = &self.params;
        let spec = p.spec();
        let rate = self.sample_rate;
        let mut out = [None; 4];
        let resonance = p.get(channel_strip::FILTER_RESONANCE);
        // The low resonance: the Q a 12 dB/oct high-pass needs for a +2 or +4 dB peak.
        // ⚠ A second-order high-pass peaks at `Q / √(1 − 1/(4Q²))`: 1.13 is +2 dB, 1.49 is +4.
        let lift_q = match p.index_at(channel_strip::LOW_RESONANCE) {
            1 => Some(1.13),
            2 => Some(1.49),
            _ => None,
        };
        let hp = p.get(channel_strip::HIGH_PASS);
        let class_a = self.family() == 5;
        // ⛔ Today's strip runs its 12 dB/oct high-pass at every setting, its minimum included
        // (a 16 Hz corner): kept, so a project saved before M12 sounds as it did.
        let (hp, hp_slope) = if class_a {
            (snap(&CLASS_A_HP_HZ, hp), 1)
        } else {
            (hp, p.index_at(channel_strip::HP_SLOPE))
        };
        let high_pass = |q: f64| Some(Band::high_pass(hp, q).coefficients(rate));
        let first_high = Some(Coefficients::analog(hp, 2.0, [1.0, 1.0, 0.0], rate));
        match hp_slope {
            1 => {
                out[0] = first_high;
                out[1] = high_pass(lift_q.unwrap_or(1.0));
            }
            2 => out[0] = first_high,
            3 => {
                out[0] = high_pass(0.541);
                out[1] = high_pass(lift_q.unwrap_or(1.307 * resonance / FLAT_Q));
            }
            _ => out[0] = high_pass(lift_q.unwrap_or(FLAT_Q)),
        }
        let lp = p.get(channel_strip::LOW_PASS);
        if lp < spec.params[channel_strip::LOW_PASS].max {
            let low_pass = |q: f64| Some(Band::low_pass(lp, q).coefficients(rate));
            let first_low = Some(Coefficients::analog(lp, 2.0, [0.0, 1.0, 1.0], rate));
            match p.index_at(channel_strip::LP_SLOPE) {
                1 => {
                    out[2] = first_low;
                    out[3] = low_pass(1.0);
                }
                2 => out[2] = first_low,
                3 => {
                    out[2] = low_pass(0.541);
                    out[3] = low_pass(1.307 * resonance / FLAT_Q);
                }
                _ => out[2] = low_pass(FLAT_Q),
            }
        }
        out
    }

    /// ⛔ **The non-Plain families' bands** for one channel, each moved by its offsets. `None`
    /// on the Plain family (its bands are the studio core's).
    #[allow(clippy::too_many_lines)]
    fn band_designs(&self, offsets: &[Offset; 10]) -> [Option<Coefficients>; 10] {
        let p = &self.params;
        let rate = self.sample_rate;
        let family = self.family();
        let mut out = [None; 10];
        if family == 0 {
            return out;
        }
        let mut put = |slot: usize, band: Band| {
            let (dg, df, dq) = offsets[slot];
            let moved = Band {
                freq_hz: band.freq_hz * df,
                q: band.q * dq,
                gain_db: if band.gain_db == 0.0 {
                    0.0
                } else {
                    band.gain_db + dg
                },
                ..band
            };
            out[slot] = Some(moved.coefficients(rate));
        };
        let low = p.get(channel_strip::LOW_GAIN);
        let low_mid = p.get(channel_strip::LOW_MID_GAIN);
        let high_mid = p.get(channel_strip::HIGH_MID_GAIN);
        let high = p.get(channel_strip::HIGH_GAIN);
        let low_hz = p.get(channel_strip::LOW_FREQ);
        let high_hz = p.get(channel_strip::HIGH_FREQ);
        let q = p.get(channel_strip::MID_Q);
        let high_mid_q = if p.on(channel_strip::SPLIT_Q) {
            p.get(channel_strip::HIGH_MID_Q)
        } else {
            q
        };
        let low_shape = p.index_at(channel_strip::LOW_SHAPE);
        let high_shape = p.index_at(channel_strip::HIGH_SHAPE);
        let outer_q = p.get(channel_strip::OUTER_Q);
        match family {
            // Early console.
            1 => {
                for (slot, hz, gain, shape, low) in [
                    (0, low_hz, low, low_shape, true),
                    (3, high_hz, high, high_shape, false),
                ] {
                    if gain != 0.0 {
                        put(
                            slot,
                            if shape == 1 {
                                Band::bell(hz, early_bell_q(hz), gain)
                            } else if low {
                                Band::low_shelf(hz, FLAT_Q, gain * 16.5 / 18.0)
                            } else {
                                Band::high_shelf(hz, FLAT_Q, gain * 16.5 / 18.0)
                            },
                        );
                    }
                }
                if low_mid != 0.0 {
                    put(
                        1,
                        Band::bell(self.low_mid_hz(), q, early_mid_gain(low_mid, q)),
                    );
                }
                if high_mid != 0.0 {
                    put(
                        2,
                        Band::bell(
                            self.high_mid_hz(),
                            high_mid_q,
                            early_mid_gain(high_mid, high_mid_q),
                        ),
                    );
                }
            }
            // Late console: proportional Q, overshooting shelves.
            2 => {
                for (slot, hz, gain, shape, low) in [
                    (0, low_hz, low, low_shape, true),
                    (3, high_hz, high, high_shape, false),
                ] {
                    if gain != 0.0 {
                        let g = gain * 17.0 / 18.0;
                        put(
                            slot,
                            if shape == 1 {
                                Band::bell(hz, proportional_q(1.0, g), g)
                            } else if low {
                                Band::low_shelf(hz, LATE_SHELF_Q, g)
                            } else {
                                Band::high_shelf(hz, LATE_SHELF_Q, g)
                            },
                        );
                    }
                }
                if low_mid != 0.0 {
                    let g = late_mid_gain(low_mid, q);
                    put(1, Band::bell(self.low_mid_hz(), proportional_q(q, g), g));
                }
                if high_mid != 0.0 {
                    let g = late_mid_gain(high_mid, high_mid_q);
                    put(
                        2,
                        Band::bell(self.high_mid_hz(), proportional_q(high_mid_q, g), g),
                    );
                }
            }
            // Proportional, four bands on switched frequencies.
            3 => {
                for (slot, gain, hz, shape) in [
                    (0, low, low_hz, low_shape),
                    (1, low_mid, self.low_mid_hz(), 1),
                    (2, high_mid, self.high_mid_hz(), 1),
                    (3, high, high_hz, high_shape),
                ] {
                    let g = proportional_step(gain);
                    if g != 0.0 {
                        let hz = snap(&PROPORTIONAL_HZ[slot], hz);
                        put(
                            slot,
                            if shape == 1 || slot == 1 || slot == 2 {
                                Band::bell(hz, proportional_q(1.0, g), g)
                            } else if slot == 0 {
                                Band::low_shelf(hz, FLAT_Q, g)
                            } else {
                                Band::high_shelf(hz, FLAT_Q, g)
                            },
                        );
                    }
                }
            }
            // Proportional, three bands, and their fixed band-pass.
            4 => {
                for (slot, row, gain, hz, shape) in [
                    (0, 0, low, low_hz, low_shape),
                    (1, 1, low_mid, self.low_mid_hz(), 1),
                    (3, 2, high, high_hz, high_shape),
                ] {
                    let g = proportional_step(gain);
                    if g != 0.0 {
                        let hz = snap(&THREE_BAND_HZ[row], hz);
                        put(
                            slot,
                            if shape == 1 || slot == 1 {
                                Band::bell(hz, proportional_q(1.0, g), g)
                            } else if slot == 0 {
                                Band::low_shelf(hz, FLAT_Q, g)
                            } else {
                                Band::high_shelf(hz, FLAT_Q, g)
                            },
                        );
                    }
                }
                out[4] = Some(Band::high_pass(50.0, FLAT_Q).coefficients(rate));
                out[5] = Some(Band::low_pass(15_000.0, FLAT_Q).coefficients(rate));
            }
            // Class A: the inductor EQ. ⛔ Its broad mid plays on either mid row, each knob
            // stepped to the nearest of its six centres: the low mid's reaches 360 Hz to 1.6 kHz,
            // the high mid's 700 Hz to 7.2 kHz. (Until 2026-11-15 it read the low mid alone, whose
            // knob stops at 2 kHz, so 3.2, 4.8 and 7.2 kHz could not be had.)
            5 => {
                if low != 0.0 {
                    put(
                        0,
                        Band::low_shelf(snap(&CLASS_A_LOW_HZ, low_hz), FLAT_Q, low),
                    );
                }
                for (slot, gain, hz) in [
                    (1, low_mid, self.low_mid_hz()),
                    (2, high_mid, self.high_mid_hz()),
                ] {
                    if gain != 0.0 {
                        put(slot, Band::bell(snap(&CLASS_A_MID_HZ, hz), 0.7, gain));
                    }
                }
                if high != 0.0 {
                    put(3, Band::high_shelf(CLASS_A_HIGH_HZ, FLAT_Q, high));
                }
            }
            // Free: every band anywhere, the outer ones of three shapes with their own Q; the
            // low mid the clean, broad one, the high mid narrower.
            6 => {
                for (slot, hz, gain, shape, low) in [
                    (0, low_hz, low, low_shape, true),
                    (3, high_hz, high, high_shape, false),
                ] {
                    if gain != 0.0 {
                        put(
                            slot,
                            match (shape, low) {
                                (1, _) => Band::bell(hz, outer_q, gain),
                                (2, true) => Band::low_shelf(hz, outer_q.max(0.8), gain),
                                (2, false) => Band::high_shelf(hz, outer_q.max(0.8), gain),
                                (_, true) => Band::low_shelf(hz, FLAT_Q, gain),
                                (_, false) => Band::high_shelf(hz, FLAT_Q, gain),
                            },
                        );
                    }
                }
                if low_mid != 0.0 {
                    put(1, Band::bell(self.low_mid_hz(), q * 0.7, low_mid));
                }
                if high_mid != 0.0 {
                    put(
                        2,
                        Band::bell(self.high_mid_hz(), high_mid_q * 1.5, high_mid),
                    );
                }
            }
            // The graphic: ten octave bands, proportional width.
            _ => {
                for (slot, hz) in GRAPHIC_HZ.iter().enumerate() {
                    let g = p.get(channel_strip::GRAPHIC + slot);
                    if g != 0.0 {
                        put(slot, Band::bell(*hz, proportional_q(1.4, g), g));
                    }
                }
            }
        }
        out
    }

    /// ⛔ **The channel this strip is** (1 … 96): `Console Channel`, or at its Auto (0) the
    /// channel its identity picks — so every new strip is a different channel, the same one
    /// on every run and render of the project. Channel 1 before the engine names it.
    fn channel(&self) -> u64 {
        let set = self.params.get(channel_strip::CONSOLE_CHANNEL).round();
        if set >= 1.0 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            return set as u64;
        }
        self.identity
            .map_or(1, |identity| 1 + identity % CONSOLE_CHANNELS)
    }

    /// ⛔⛔ **D5: one channel's offsets**, drawn once from its seed (the channel and the side):
    /// the ten bands' first, then the console's (`Variation::draw`) — nothing at all while the
    /// console is off.
    fn offsets(&self, side: usize) -> ([Offset; 10], Variation) {
        let mut offsets = [NO_OFFSET; 10];
        if self.params.index_at(channel_strip::CONSOLE) == 0 {
            return (offsets, Variation::NONE);
        }
        let side = if self.params.on(channel_strip::MATCHED_PAIR) {
            0
        } else {
            side
        };
        let mut dice = rng::stream(
            self.channel().wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ side as u64,
            "fx/channel_strip/variation",
        );
        for slot in &mut offsets {
            *slot = (
                dice.bipolar() * 0.15,
                1.0 + dice.bipolar() * 0.015,
                1.0 + dice.bipolar() * 0.03,
            );
        }
        (offsets, Variation::draw(&mut dice))
    }

    /// ⛔ **The console's settings**, from this strip's own controls.
    fn console_settings(&self) -> ConsoleSettings {
        let p = &self.params;
        ConsoleSettings {
            colour: p.index_at(channel_strip::CONSOLE),
            bus: p.index_at(channel_strip::CONSOLE_STAGE) == 1,
            drive_db: p.get(channel_strip::DRIVE),
            mic_input: p.on(channel_strip::MIC_INPUT),
            distortion_db: p.get(channel_strip::THD),
            noise: p.on(channel_strip::HISS),
            preamp_gain_db: p.get(channel_strip::PREAMP_GAIN),
            crosstalk: p.on(channel_strip::CROSSTALK),
            channel: self.channel(),
        }
    }

    /// ⛔ **Redesign after a control moved** — every bank, both channels, the console's models.
    /// Fixed-size arithmetic, nothing allocated: run on the block after a move.
    fn redesign(&mut self) {
        self.plain = self.plain_settings();
        let filters = self.filter_designs();
        let p = &self.params;
        let rate = self.sample_rate;
        let comp_key = [
            (p.get(channel_strip::COMP_KEY_HP) > p.spec().params[channel_strip::COMP_KEY_HP].min)
                .then(|| {
                    Band::high_pass(p.get(channel_strip::COMP_KEY_HP), FLAT_Q).coefficients(rate)
                }),
            (p.get(channel_strip::COMP_KEY_SHELF) != 0.0).then(|| {
                Band::low_shelf(
                    p.get(channel_strip::COMP_KEY_SHELF_FREQ),
                    FLAT_Q,
                    p.get(channel_strip::COMP_KEY_SHELF),
                )
                .coefficients(rate)
            }),
            (p.get(channel_strip::COMP_KEY_BELL) != 0.0).then(|| {
                Band::bell(
                    p.get(channel_strip::COMP_KEY_BELL_FREQ),
                    1.0,
                    p.get(channel_strip::COMP_KEY_BELL),
                )
                .coefficients(rate)
            }),
        ];
        let gate_key = [
            (p.get(channel_strip::GATE_KEY_HP) > p.spec().params[channel_strip::GATE_KEY_HP].min)
                .then(|| {
                    Band::high_pass(p.get(channel_strip::GATE_KEY_HP), FLAT_Q).coefficients(rate)
                }),
            (p.get(channel_strip::GATE_KEY_LP) < p.spec().params[channel_strip::GATE_KEY_LP].max)
                .then(|| {
                    Band::low_pass(p.get(channel_strip::GATE_KEY_LP), FLAT_Q).coefficients(rate)
                }),
        ];
        let mut variations = [Variation::NONE; CHANNELS];
        for (side, variation) in variations.iter_mut().enumerate() {
            let (offsets, drawn) = self.offsets(side);
            *variation = drawn;
            let bands = self.band_designs(&offsets);
            self.filters.set(side, filters);
            self.key_filters.set(side, filters);
            self.bands.set(side, bands);
            self.key_bands.set(side, bands);
            self.comp_key.set(side, comp_key);
            self.gate_key.set(side, gate_key);
        }
        let console = self.console_settings();
        self.console.set(&console, &variations);
        for (index, design) in self.band_design.iter_mut().enumerate() {
            let base = if index == 0 {
                channel_strip::DYN1
            } else {
                channel_strip::DYN2
            };
            let p = &self.params;
            let hz = p.get(base + 2);
            let q = p.get(base + 3);
            let coefficients = match p.index_at(base + 1) {
                0 => Band::low_pass(hz, FLAT_Q).coefficients(rate),
                3 => Band::high_pass(hz, FLAT_Q).coefficients(rate),
                2 => Band::band_pass(hz, q * 4.0)
                    .coefficients(rate)
                    .normalised_band_pass(q * 4.0),
                _ => Band::band_pass(hz, q)
                    .coefficients(rate)
                    .normalised_band_pass(q),
            };
            *design = BandDesign {
                on: p.on(base),
                coefficients,
                threshold_db: p.get(base + 4),
                range_db: p.get(base + 5),
            };
        }
        for side in 0..CHANNELS {
            for (index, state) in self.band_state[side].iter_mut().enumerate() {
                state
                    .filter
                    .set_coefficients(self.band_design[index].coefficients);
                state
                    .detect
                    .set_coefficients(self.band_design[index].coefficients);
            }
        }
        let time = |s: f64| crate::filter::time_coefficient(s, rate);
        self.band_env = (time(0.001), time(0.06), time(0.002), time(0.08));
        self.designed = self.generation;
    }

    /// What every section asks this block.
    fn plan(&self) -> Plan {
        let p = &self.params;
        Plan {
            order: order_of(p.get(channel_strip::SECTION_ORDER)),
            eq_to_key: p.index_at(channel_strip::EQ_TO_KEY),
            family: self.family(),
            eq_channels: p.index_at(channel_strip::EQ_CHANNELS),
            comp_on: p.on(channel_strip::COMP_ON),
            gate_on: p.on(channel_strip::GATE_ON),
            listen: p.index_at(channel_strip::KEY_LISTEN),
            stereo: p.index_at(channel_strip::DYN_STEREO),
            external: p.on(channel_strip::EXTERNAL_KEY),
            bands_on: p.on(channel_strip::DYN1) || p.on(channel_strip::DYN2),
            sat: p.get(channel_strip::SAT_AMOUNT) / 100.0,
            sat_character: p.index_at(channel_strip::SAT_CHARACTER),
            console: p.index_at(channel_strip::CONSOLE),
            monitor: p.index_at(channel_strip::MONITOR),
            polarity: p.on(channel_strip::POLARITY),
        }
    }

    /// ⛔ **The compressor's settings**, per character (the module note): its knee, whether it
    /// reads its own output, its attack's floor and its release's memory.
    fn comp_plan(&self) -> CompPlan {
        let p = &self.params;
        let rate = self.sample_rate;
        let character = p.index_at(channel_strip::COMP_CHARACTER);
        let ratio_max = p.spec().params[channel_strip::COMP_RATIO].max;
        let ratio = p.get(channel_strip::COMP_RATIO);
        let ratio = if ratio >= ratio_max {
            f64::INFINITY
        } else {
            ratio
        };
        let threshold = p.get(channel_strip::COMP_THRESHOLD);
        let (knee, feedback) = match character {
            1 => (4.0, true),
            2 => (10.0, false),
            3 => (12.0, false),
            4 => (0.0, true),
            5 => (6.0, false),
            _ => (2.0, false),
        };
        let mut attack_ms = match p.index_at(channel_strip::COMP_ATTACK_MODE) {
            2 => 1.0,
            _ => p.get(channel_strip::COMP_ATTACK),
        };
        if character == 2 {
            // ⚠ An optical cell cannot move faster than its light does.
            attack_ms = attack_ms.max(10.0);
        }
        let release_ms = p.get(channel_strip::COMP_RELEASE);
        let release_mode = p.index_at(channel_strip::COMP_RELEASE_MODE);
        let coefficient = |ms: f64| (-1.0 / (ms.max(0.01) * 0.001 * rate)).exp();
        let makeup_db = if p.on(channel_strip::COMP_AUTO_MAKEUP) {
            -0.5 * gain_reduction_db(0.0, threshold, ratio, knee)
        } else {
            0.0
        };
        CompPlan {
            threshold,
            ratio,
            knee,
            feedback,
            attack: coefficient(attack_ms),
            attack_mode: p.index_at(channel_strip::COMP_ATTACK_MODE),
            release: coefficient(release_ms),
            slow_release: coefficient(release_ms * if release_mode == 1 { 5.0 } else { 8.0 }),
            program_release: release_mode > 0 || character == 2,
            makeup: level::from_db(makeup_db + p.get(channel_strip::COMP_OUTPUT)),
            mix: p.get(channel_strip::COMP_MIX) / 100.0,
            colour: feedback,
        }
    }

    /// The gate's settings.
    fn gate_plan(&self) -> GatePlan {
        let p = &self.params;
        let rate = self.sample_rate;
        let coefficient = |ms: f64| (-1.0 / (ms.max(0.01) * 0.001 * rate)).exp();
        GatePlan {
            threshold: p.get(channel_strip::GATE_THRESHOLD),
            hysteresis: p.get(channel_strip::GATE_HYSTERESIS),
            // ⚠ The expander's 1:2, the gate's steep enough to be one.
            ratio: if p.index_at(channel_strip::GATE_MODE) == 1 {
                50.0
            } else {
                2.0
            },
            range: p.get(channel_strip::GATE_RANGE),
            attack: coefficient(p.get(channel_strip::GATE_ATTACK)),
            release: coefficient(p.get(channel_strip::GATE_RELEASE)),
            invert: p.on(channel_strip::GATE_INVERT),
        }
    }
}

/// ⛔⛔ **One sample of the compressor's gain**, on the one gain computer: the reduction the
/// static curve asks at `level`, moved toward at the attack and away at the release (a long
/// passage releasing slower when the release is program-dependent), the make-up after.
#[inline]
fn comp_gain(state: &mut CompState, level: f64, plan: &CompPlan, rate: f64) -> f64 {
    let level_db = level::to_db(level.max(1e-9));
    let target = gain_reduction_db(level_db, plan.threshold, plan.ratio, plan.knee);
    if target < state.gr_db {
        let attack = if plan.attack_mode == 1 {
            // ⛔ Program-dependent: a big jump is caught faster (30 ms down to 1 ms).
            let jump = state.gr_db - target;
            let ms = (30.0 / (1.0 + jump / 3.0)).clamp(1.0, 30.0);
            (-1.0 / (ms * 0.001 * rate)).exp()
        } else {
            plan.attack
        };
        state.gr_db = target + (state.gr_db - target) * attack;
    } else {
        let release = if plan.program_release {
            // ⛔ The longer it has been compressing, the slower it lets go — a transient
            // releases on the knob's time, a held passage on the slow one.
            plan.release + (plan.slow_release - plan.release) * state.held
        } else {
            plan.release
        };
        state.gr_db = target + (state.gr_db - target) * release;
    }
    state.gr_db = flush_denormal(state.gr_db);
    let pressing = if state.gr_db < -1.0 { 1.0 } else { 0.0 };
    state.held = flush_denormal(state.held + (pressing - state.held) * (1.0 / rate));
    level::from_db(state.gr_db)
}

/// ⛔⛔ **One sample of the expander/gate's gain**, on the same gain computer, mirrored: under
/// its threshold the level falls `ratio − 1` decibels for every one the signal does, to the
/// floor. Hysteresis: open, it shuts only below the threshold less the hysteresis.
#[inline]
fn gate_gain(state: &mut GateState, key: f64, plan: &GatePlan) -> f64 {
    let level_db = level::to_db(state.follower.process(key).max(1e-9));
    if state.open {
        if level_db < plan.threshold - plan.hysteresis {
            state.open = false;
        }
    } else if level_db > plan.threshold {
        state.open = true;
    }
    let active = if state.open {
        plan.threshold - plan.hysteresis
    } else {
        plan.threshold
    };
    let target = ((plan.ratio - 1.0) * gain_reduction_db(-level_db, -active, f64::INFINITY, 0.0))
        .max(-plan.range);
    let coefficient = if target > state.gain_db {
        plan.attack
    } else {
        plan.release
    };
    state.gain_db = flush_denormal(target + (state.gain_db - target) * coefficient);
    level::from_db(state.gain_db)
}

/// ⛔ **The studio's EQ on a pair, only what it changed written back** — so with every band at
/// 0 dB a lane the filters before it left in `f64` passes bit for bit, never through `f32`.
fn run_core(core: &mut Core, settings: &EqSettings, left: &mut [f64], right: &mut [f64]) {
    let Core { eq, lanes } = core;
    eq.set(settings);
    lanes.run_keeping_untouched(left, right, |l, r| eq.process(l, r));
}

/// `(l, r)` to `(m, s)` in place.
fn to_mid_side(left: &mut [f64], right: &mut [f64]) {
    for (l, r) in left.iter_mut().zip(right.iter_mut()) {
        let (a, b) = (*l, *r);
        *l = (a + b) * 0.5;
        *r = (a - b) * 0.5;
    }
}

/// `(m, s)` back to `(l, r)` in place.
fn from_mid_side(left: &mut [f64], right: &mut [f64]) {
    for (l, r) in left.iter_mut().zip(right.iter_mut()) {
        let (m, s) = (*l, *r);
        *l = m + s;
        *r = m - s;
    }
}

impl ChannelStrip {
    /// ⛔ **One piece of a block**, at most the key buffers long.
    #[allow(clippy::too_many_lines)]
    fn process_piece(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        external: Option<[&[f64]; CHANNELS]>,
        context: Context<'_>,
        plan: &Plan,
    ) {
        let n = left.len().min(right.len());
        let (left, right) = (&mut left[..n], &mut right[..n]);

        // ── Input trim and polarity ──
        let sign = if plan.polarity { -1.0 } else { 1.0 };
        for i in 0..n {
            let gain = self.input.advance() * sign;
            left[i] *= gain;
            right[i] *= gain;
            self.in_peak = self.in_peak.max(left[i].abs()).max(right[i].abs());
        }

        // ── The console (the shared console drive; nothing while it is off) ──
        if plan.console > 0 {
            self.console.process(left, right, context.seed);
        }

        // ── The five sections, in their order ──
        for section in plan.order {
            match section {
                FILTERS => {
                    if plan.eq_to_key == 0 && self.filters.active() {
                        for i in 0..n {
                            left[i] = self.filters.process(0, left[i]);
                            right[i] = self.filters.process(1, right[i]);
                        }
                    }
                }
                EQ => {
                    if plan.eq_to_key < 2 {
                        self.run_eq(left, right, plan);
                    }
                }
                DYNAMICS => self.run_dynamics(left, right, external, plan),
                DYN_BANDS => {
                    if plan.bands_on {
                        self.run_bands(left, right, external, plan);
                    }
                }
                _ => {
                    if plan.sat > 0.0 {
                        self.run_saturation(left, right, plan);
                    }
                }
            }
        }

        // ── The output, and a key listen in its place ──
        if plan.listen > 0 {
            left.copy_from_slice(&self.listen[0][..n]);
            right.copy_from_slice(&self.listen[1][..n]);
        }
        for i in 0..n {
            let gain = self.output.advance();
            left[i] *= gain;
            right[i] *= gain;
        }
        // ── The monitor ──
        for i in 0..n {
            let (l, r) = (left[i], right[i]);
            let (a, b) = match plan.monitor {
                1 | 4 => {
                    let m = 0.5 * (l + r);
                    (m, m)
                }
                2 => (l, l),
                3 => (r, r),
                5 => {
                    let s = 0.5 * (l - r);
                    (s, s)
                }
                _ => (l, r),
            };
            left[i] = a;
            right[i] = b;
            self.out_peak = self.out_peak.max(a.abs()).max(b.abs());
        }
    }

    /// ⛔ **The EQ**: the Plain family on the studio's core, the others on the bank; on both
    /// channels, the mid only or the side only.
    fn run_eq(&mut self, left: &mut [f64], right: &mut [f64], plan: &Plan) {
        let n = left.len();
        let plain = plan.family == 0;
        if !plain && !self.bands.active() {
            return;
        }
        let one_side = plan.eq_channels;
        if one_side > 0 {
            to_mid_side(left, right);
        }
        if plain {
            // ⚠ The other side kept aside and put back, so only the mid (or the side) changes.
            if one_side > 0 {
                let kept = if one_side == 1 { &*right } else { &*left };
                self.spare[..n].copy_from_slice(kept);
            }
            run_core(&mut self.core, &self.plain, left, right);
            match one_side {
                1 => right.copy_from_slice(&self.spare[..n]),
                2 => left.copy_from_slice(&self.spare[..n]),
                _ => {}
            }
        } else {
            for i in 0..n {
                if one_side != 2 {
                    left[i] = self.bands.process(0, left[i]);
                }
                if one_side == 0 {
                    right[i] = self.bands.process(1, right[i]);
                } else if one_side == 2 {
                    right[i] = self.bands.process(0, right[i]);
                }
            }
        }
        if one_side > 0 {
            from_mid_side(left, right);
        }
    }

    /// ⛔⛔ **The dynamics**: the key built (the external key or this signal; the filters and
    /// the EQ moved into it when asked), each detector's own key filters, the compressor and
    /// the expander/gate on the one gain computer, linked, dual or mid/side.
    #[allow(clippy::too_many_lines)]
    fn run_dynamics(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        external: Option<[&[f64]; CHANNELS]>,
        plan: &Plan,
    ) {
        if !plan.comp_on && !plan.gate_on && plan.listen == 0 {
            // ⛔ A section that is off costs nothing.
            self.comp_gr = 0.0;
            self.gate_gr = 0.0;
            return;
        }
        let n = left.len();
        let mut key = core::mem::take(&mut self.key);
        let [key_left, key_right] = &mut key;
        let (key_left, key_right) = (&mut key_left[..n], &mut key_right[..n]);
        match external.filter(|_| plan.external) {
            Some([a, b]) => {
                for i in 0..n {
                    key_left[i] = a.get(i).copied().unwrap_or(0.0);
                    key_right[i] = b.get(i).copied().unwrap_or(0.0);
                }
            }
            None => {
                key_left.copy_from_slice(left);
                key_right.copy_from_slice(right);
            }
        }
        let mid_side = plan.stereo == 2;
        if mid_side {
            to_mid_side(left, right);
            to_mid_side(key_left, key_right);
        }
        // The filters, and the EQ, in the key rather than the audio.
        if plan.eq_to_key >= 1 && self.key_filters.active() {
            for i in 0..n {
                key_left[i] = self.key_filters.process(0, key_left[i]);
                key_right[i] = self.key_filters.process(1, key_right[i]);
            }
        }
        if plan.eq_to_key == 2 {
            if plan.family == 0 {
                run_core(&mut self.key_core, &self.plain, key_left, key_right);
            } else if self.key_bands.active() {
                for i in 0..n {
                    key_left[i] = self.key_bands.process(0, key_left[i]);
                    key_right[i] = self.key_bands.process(1, key_right[i]);
                }
            }
        }
        let comp = self.comp_plan();
        let gate = self.gate_plan();
        let linked = plan.stereo == 0;
        let rate = self.sample_rate;
        for i in 0..n {
            let keys = [key_left[i], key_right[i]];
            let comp_keys = [
                self.comp_key.process(0, keys[0]),
                self.comp_key.process(1, keys[1]),
            ];
            let gate_keys = [
                self.gate_key.process(0, keys[0]),
                self.gate_key.process(1, keys[1]),
            ];
            match plan.listen {
                1 => {
                    self.listen[0][i] = comp_keys[0];
                    self.listen[1][i] = comp_keys[1];
                }
                2 => {
                    self.listen[0][i] = gate_keys[0];
                    self.listen[1][i] = gate_keys[1];
                }
                _ => {}
            }
            let audio = [left[i], right[i]];
            let mut gains = [1.0_f64; CHANNELS];
            let mut wet = [1.0_f64; CHANNELS];
            if plan.comp_on {
                // ⚠ A feedback character reads its own output — unless an external key is
                // driving it, which only a feed-forward detector can take.
                let feedback = comp.feedback && !(plan.external && external.is_some());
                let source = |channel: usize, state: &CompState| {
                    if feedback {
                        state.last_out
                    } else {
                        comp_keys[channel]
                    }
                };
                if linked {
                    let louder = source(0, &self.comp[0])
                        .abs()
                        .max(source(1, &self.comp[0]).abs());
                    let level = self.comp[0].follower.process(louder);
                    let g = comp_gain(&mut self.comp[0], level, &comp, rate);
                    wet = [g, g];
                } else {
                    for (channel, (state, gain)) in
                        self.comp.iter_mut().zip(wet.iter_mut()).enumerate()
                    {
                        let s = source(channel, state);
                        let level = state.follower.process(s);
                        *gain = comp_gain(state, level, &comp, rate);
                    }
                }
            }
            if plan.gate_on {
                if linked {
                    let louder = gate_keys[0].abs().max(gate_keys[1].abs());
                    let g = gate_gain(&mut self.gate[0], louder, &gate);
                    gains = [g, g];
                } else {
                    for channel in 0..CHANNELS {
                        gains[channel] =
                            gate_gain(&mut self.gate[channel], gate_keys[channel], &gate);
                    }
                }
            }
            for channel in 0..CHANNELS {
                let x = audio[channel];
                let mut y = x;
                if plan.comp_on {
                    let mut compressed = x * wet[channel] * comp.makeup;
                    if comp.colour {
                        // ⚠ The coloured characters: a soft top on what they let through.
                        compressed = 1.2 * (compressed / 1.2).tanh();
                    }
                    y = x + comp.mix * (compressed - x);
                    let state = if linked { 0 } else { channel };
                    if channel == 0 || !linked {
                        self.comp[state].last_out = y;
                    } else {
                        self.comp[0].last_out = self.comp[0].last_out.abs().max(y.abs());
                    }
                }
                if plan.gate_on {
                    y = if gate.invert {
                        y * (1.0 - gains[channel])
                    } else {
                        y * gains[channel]
                    };
                }
                if channel == 0 {
                    left[i] = y;
                } else {
                    right[i] = y;
                }
            }
        }
        if mid_side {
            from_mid_side(left, right);
            if plan.listen > 0 {
                let [a, b] = &mut self.listen;
                from_mid_side(&mut a[..n], &mut b[..n]);
            }
        }
        self.comp_gr = if plan.comp_on {
            self.comp[0].gr_db.min(self.comp[1].gr_db)
        } else {
            0.0
        };
        self.gate_gr = if plan.gate_on {
            self.gate[0].gain_db.min(self.gate[1].gain_db)
        } else {
            0.0
        };
        self.key = key;
    }

    /// ⛔ **The two dynamic bands**: each band of the key over its threshold cuts the same band
    /// of the audio by what the gain computer asks, to its range — `x + (g − 1)·band(x)`.
    fn run_bands(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        external: Option<[&[f64]; CHANNELS]>,
        plan: &Plan,
    ) {
        let (attack_level, release_level, attack_gain, release_gain) = self.band_env;
        for i in 0..left.len() {
            let audio = [left[i], right[i]];
            let keys = match external.filter(|_| plan.external) {
                Some([a, b]) => [
                    a.get(i).copied().unwrap_or(0.0),
                    b.get(i).copied().unwrap_or(0.0),
                ],
                None => audio,
            };
            let gain = self.band_output.advance();
            for channel in 0..CHANNELS {
                let mut y = audio[channel];
                for (index, design) in self.band_design.iter().enumerate() {
                    let state = &mut self.band_state[channel][index];
                    let banded = state.filter.process(y);
                    let detected = state.detect.process(keys[channel]).abs();
                    if !design.on {
                        continue;
                    }
                    let coefficient = if detected > state.level {
                        attack_level
                    } else {
                        release_level
                    };
                    state.level = flush_denormal(detected + (state.level - detected) * coefficient);
                    let target = gain_reduction_db(
                        level::to_db(state.level.max(1e-9)),
                        design.threshold_db,
                        4.0,
                        6.0,
                    )
                    .max(-design.range_db);
                    let coefficient = if target < state.gr_db {
                        attack_gain
                    } else {
                        release_gain
                    };
                    state.gr_db = flush_denormal(target + (state.gr_db - target) * coefficient);
                    y += (level::from_db(state.gr_db) - 1.0) * banded;
                }
                if channel == 0 {
                    left[i] = y * gain;
                } else {
                    right[i] = y * gain;
                }
            }
        }
        for (index, reading) in self.band_gr.iter_mut().enumerate() {
            *reading = self.band_state[0][index]
                .gr_db
                .min(self.band_state[1][index].gr_db);
        }
    }

    /// ⛔ **The saturation**: odd, even, a clipper or a crush, driven by its amount and handed
    /// back its gain (unity at small signals).
    fn run_saturation(&mut self, left: &mut [f64], right: &mut [f64], plan: &Plan) {
        let drive =
            level::from_db(plan.sat * 18.0) * if plan.sat_character == 3 { 4.0 } else { 1.0 };
        let curve = match plan.sat_character {
            2 | 3 => Curve::HardClip,
            _ => Curve::Tanh,
        };
        const BIAS: f64 = 0.3;
        let rest = BIAS.tanh();
        let slope = 1.0 - rest * rest;
        for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
            let shaper = &mut self.sat[channel];
            shaper.set_curve(curve);
            for sample in lane.iter_mut() {
                let y = if plan.sat_character == 1 {
                    let even = ((*sample * drive + BIAS).tanh() - rest) / (slope * drive);
                    self.sat_dc[channel].process(even)
                } else {
                    shaper.process(*sample * drive) / drive
                };
                *sample = y;
            }
        }
    }

    /// The linear curve of one side, without the trims.
    fn side_db_at(&self, side: usize, freq_hz: f64, plan: &Plan) -> f64 {
        let rate = self.sample_rate;
        let mut db = self.console.colour_db_at(side, freq_hz);
        if plan.eq_to_key == 0 {
            db += self.filters.db_at(side, freq_hz, rate);
        }
        // ⚠ The EQ on the side alone leaves a centred sound — the one a curve describes —
        // untouched.
        if plan.eq_to_key < 2 && plan.eq_channels != 2 {
            db += if plan.family == 0 {
                #[allow(clippy::cast_possible_truncation)]
                f64::from(response_db(&self.plain, freq_hz as f32, rate as f32))
            } else {
                self.bands
                    .db_at(if plan.eq_channels == 1 { 0 } else { side }, freq_hz, rate)
            };
        }
        db
    }
}

impl StockDevice for ChannelStrip {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        let piece = max_block.max(1);
        self.core = Core::new(sample_rate, piece);
        self.key_core = Core::new(sample_rate, piece);
        self.filters = SectionBank::default();
        self.bands = SectionBank::default();
        self.console.prepare(sample_rate);
        self.key_filters = SectionBank::default();
        self.key_bands = SectionBank::default();
        self.comp_key = SectionBank::default();
        self.gate_key = SectionBank::default();
        self.comp = [CompState::new(sample_rate); CHANNELS];
        self.gate = [GateState::new(sample_rate); CHANNELS];
        self.band_state = [[BandState::default(); 2]; CHANNELS];
        self.sat = [Shaper::new(Curve::Tanh); CHANNELS];
        self.sat_dc = [DcBlocker::new(5.0, sample_rate); CHANNELS];
        self.key = [vec![0.0; piece], vec![0.0; piece]];
        self.listen = [vec![0.0; piece], vec![0.0; piece]];
        self.spare = vec![0.0; piece];
        for glide in [&mut self.input, &mut self.output, &mut self.band_output] {
            glide.prepare(sample_rate);
        }
        self.redesign();
        self.settle();
    }

    fn settle(&mut self) {
        self.redesign();
        let plain = self.plain;
        self.core.jump(&plain);
        self.key_core.jump(&plain);
        self.input
            .jump(level::from_db(self.params.get(channel_strip::INPUT_TRIM)));
        self.output
            .jump(level::from_db(self.params.get(channel_strip::OUTPUT)));
        self.band_output
            .jump(level::from_db(self.params.get(channel_strip::DYN_OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        self.generation = self.generation.wrapping_add(1);
    }

    fn set_identity(&mut self, identity: [u8; 16]) {
        self.identity = Some(identity_seed(identity));
        self.generation = self.generation.wrapping_add(1);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ Nothing looks ahead and nothing is oversampled: the saturation's antialiasing is
        // the shaper's own, half a sample.
        0
    }

    fn reset(&mut self) {
        let plain = self.plain;
        self.core.jump(&plain);
        self.key_core.jump(&plain);
        for bank in [&mut self.filters, &mut self.key_filters] {
            bank.reset();
        }
        for bank in [&mut self.bands, &mut self.key_bands] {
            bank.reset();
        }
        self.console.reset();
        self.comp_key.reset();
        self.gate_key.reset();
        let rate = self.sample_rate;
        self.comp = [CompState::new(rate); CHANNELS];
        self.gate = [GateState::new(rate); CHANNELS];
        for row in &mut self.band_state {
            for state in row {
                state.filter.reset();
                state.detect.reset();
                state.level = 0.0;
                state.gr_db = 0.0;
            }
        }
        for shaper in &mut self.sat {
            shaper.reset();
        }
        for dc in &mut self.sat_dc {
            dc.reset();
        }
        self.in_peak = 0.0;
        self.out_peak = 0.0;
        self.comp_gr = 0.0;
        self.gate_gr = 0.0;
        self.band_gr = [0.0; 2];
    }

    fn takes_key(&self) -> bool {
        // ⛔ It has a side-chain input; `External Key` says whether the dynamics hear it.
        true
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.process_with(block, Some(key));
    }

    fn reduction_db(&self) -> Option<f64> {
        let p = &self.params;
        (p.on(channel_strip::COMP_ON) || p.on(channel_strip::GATE_ON))
            .then_some(self.comp_gr + self.gate_gr)
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        #[allow(clippy::cast_possible_truncation)]
        {
            out[reading::INPUT] = level::to_db(self.in_peak.max(1e-6)) as f32;
            out[reading::OUTPUT] = level::to_db(self.out_peak.max(1e-6)) as f32;
            out[reading::COMPRESSOR] = self.comp_gr as f32;
            out[reading::GATE] = self.gate_gr as f32;
            out[reading::BAND_1] = self.band_gr[0] as f32;
            out[reading::BAND_2] = self.band_gr[1] as f32;
        }
        true
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        let trims =
            self.params.get(channel_strip::INPUT_TRIM) + self.params.get(channel_strip::OUTPUT);
        if self.designed == self.generation {
            let plan = self.plan();
            let db =
                (self.side_db_at(0, freq_hz, &plan) + self.side_db_at(1, freq_hz, &plan)) / 2.0;
            Some(db + trims)
        } else {
            // ⚠ Asked between a move and the next block: drawn from a fresh design, never a
            // stale one. Off the audio thread, where a curve is drawn.
            let mut fresh = Self::new(self.params.spec());
            fresh.params = self.params.clone();
            fresh.sample_rate = self.sample_rate;
            fresh.identity = self.identity;
            fresh.console.prepare(self.sample_rate);
            fresh.redesign();
            let plan = fresh.plan();
            let db =
                (fresh.side_db_at(0, freq_hz, &plan) + fresh.side_db_at(1, freq_hz, &plan)) / 2.0;
            Some(db + trims)
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.process_with(block, None);
    }
}

impl ChannelStrip {
    /// One block, keyed or not, in pieces no longer than the key buffers.
    fn process_with(&mut self, block: &mut Block<'_>, external: Option<[&[f64]; CHANNELS]>) {
        if self.designed != self.generation {
            self.redesign();
        }
        self.input
            .set(level::from_db(self.params.get(channel_strip::INPUT_TRIM)));
        self.output
            .set(level::from_db(self.params.get(channel_strip::OUTPUT)));
        self.band_output
            .set(level::from_db(self.params.get(channel_strip::DYN_OUTPUT)));
        if self.key[0].is_empty() {
            // ⚠ Never prepared: nothing reserved to run in, so nothing is done.
            return;
        }
        let plan = self.plan();
        let context = block.context;
        let piece = self.key[0].len();
        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        // ⚠ The meters fall 20 dB a second.
        #[allow(clippy::cast_precision_loss)]
        let fall = level::from_db(-20.0 * frames as f64 / self.sample_rate);
        self.in_peak *= fall;
        self.out_peak *= fall;
        let mut at = 0;
        while at < frames {
            let take = piece.min(frames - at);
            let keys = external.map(|[a, b]| {
                [
                    a.get(at..(at + take).min(a.len())).unwrap_or(&[]),
                    b.get(at..(at + take).min(b.len())).unwrap_or(&[]),
                ]
            });
            self.process_piece(
                &mut left[at..at + take],
                &mut right[at..at + take],
                keys,
                context,
                &plan,
            );
            at += take;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{measure_db_at, render_stereo, sine, GATE_RATE};

    fn strip(controls: &[(usize, f64)]) -> Box<dyn StockDevice> {
        registry::build_with("channel_strip", controls, GATE_RATE, 512).expect("it builds")
    }

    #[test]
    fn the_channel_strips_control_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("channel_strip").expect("in the roster");
        assert_eq!(spec.params.len(), COUNT);
        for (index, id) in [
            (EQ_FAMILY, "eq_family"),
            (LOW_SHAPE, "low_shape"),
            (HIGH_SHAPE, "high_shape"),
            (OUTER_Q, "outer_q"),
            (SPLIT_Q, "split_q"),
            (HIGH_MID_Q, "high_mid_q"),
            (LOW_MID_RANGE, "low_mid_range"),
            (HIGH_MID_RANGE, "high_mid_range"),
            (GRAPHIC, "graphic_31"),
            (GRAPHIC + 9, "graphic_16k"),
            (EQ_CHANNELS, "eq_channels"),
            (HP_SLOPE, "hp_slope"),
            (LOW_PASS, "low_pass"),
            (LP_SLOPE, "lp_slope"),
            (FILTER_RESONANCE, "filter_resonance"),
            (LOW_RESONANCE, "low_resonance"),
            (SECTION_ORDER, "section_order"),
            (EQ_TO_KEY, "eq_to_key"),
            (COMP_ON, "comp_on"),
            (COMP_CHARACTER, "comp_character"),
            (COMP_THRESHOLD, "comp_threshold"),
            (COMP_RATIO, "comp_ratio"),
            (COMP_ATTACK_MODE, "comp_attack_mode"),
            (COMP_ATTACK, "comp_attack"),
            (COMP_RELEASE_MODE, "comp_release_mode"),
            (COMP_RELEASE, "comp_release"),
            (COMP_AUTO_MAKEUP, "comp_auto_makeup"),
            (COMP_OUTPUT, "comp_output"),
            (COMP_MIX, "comp_mix"),
            (COMP_KEY_HP, "comp_key_hp"),
            (COMP_KEY_SHELF, "comp_key_shelf"),
            (COMP_KEY_SHELF_FREQ, "comp_key_shelf_freq"),
            (COMP_KEY_BELL, "comp_key_bell"),
            (COMP_KEY_BELL_FREQ, "comp_key_bell_freq"),
            (GATE_ON, "gate_on"),
            (GATE_MODE, "gate_mode"),
            (GATE_THRESHOLD, "gate_threshold"),
            (GATE_RANGE, "gate_range"),
            (GATE_HYSTERESIS, "gate_hysteresis"),
            (GATE_ATTACK, "gate_attack"),
            (GATE_RELEASE, "gate_release"),
            (GATE_INVERT, "gate_invert"),
            (GATE_KEY_HP, "gate_key_hp"),
            (GATE_KEY_LP, "gate_key_lp"),
            (DYN_STEREO, "dyn_stereo"),
            (EXTERNAL_KEY, "external_key"),
            (KEY_LISTEN, "key_listen"),
            (DYN1, "dyn1_on"),
            (DYN1 + 5, "dyn1_range"),
            (DYN2, "dyn2_on"),
            (DYN2 + 5, "dyn2_range"),
            (DYN_OUTPUT, "dyn_output"),
            (SAT_CHARACTER, "sat_character"),
            (SAT_AMOUNT, "sat_amount"),
            (CONSOLE, "console"),
            (CONSOLE_STAGE, "console_stage"),
            (DRIVE, "drive"),
            (MIC_INPUT, "mic_input"),
            (THD, "thd"),
            (HISS, "hiss"),
            (PREAMP_GAIN, "preamp_gain"),
            (CROSSTALK, "crosstalk"),
            (CONSOLE_CHANNEL, "console_channel"),
            (MATCHED_PAIR, "matched_pair"),
            (INPUT_TRIM, "input_trim"),
            (POLARITY, "polarity"),
            (MONITOR, "monitor"),
        ] {
            assert_eq!(spec.params[index].id, id, "index {index}");
        }
    }

    #[test]
    fn channel_strip_at_its_defaults_is_flat_above_its_high_pass() {
        let mut device = strip(&[]);
        for probe in [200.0, 1_000.0, 8_000.0] {
            let measured = measure_db_at(device.as_mut(), probe, 48_000.0);
            assert!(measured.abs() < 0.1, "at {probe} Hz: {measured:.3} dB");
        }
    }

    /// ⛔ **A project saved before M12 sounds as it did**: the Plain family's curve is the one
    /// today's strip drew — the studio core's four bands and its 12 dB/oct high-pass — to a
    /// thousandth of a decibel, at a spread of settings.
    #[test]
    fn the_plain_family_draws_the_curve_the_old_strip_drew() {
        for (hp, low, low_mid, high_mid, q, high) in [
            (16.0, 0.0, 0.0, 0.0, 0.9, 0.0),
            (80.0, 6.0, -4.0, 3.0, 1.4, -2.0),
            (300.0, -9.0, 8.0, -12.0, 0.3, 10.0),
        ] {
            let device = strip(&[
                (HIGH_PASS, hp),
                (LOW_GAIN, low),
                (LOW_MID_GAIN, low_mid),
                (HIGH_MID_GAIN, high_mid),
                (MID_Q, q),
                (HIGH_GAIN, high),
            ]);
            let p = |index: usize| device.param(index);
            // ⛔ Today's strip's settings, exactly as it built them before M12.
            let old = core_settings(
                &[
                    band(EqKind::HighPass12, p(HIGH_PASS), 0.0, FLAT_Q),
                    band(EqKind::LowShelf, p(LOW_FREQ), p(LOW_GAIN), FLAT_Q),
                    band(EqKind::Bell, p(LOW_MID_FREQ), p(LOW_MID_GAIN), p(MID_Q)),
                    band(EqKind::Bell, p(HIGH_MID_FREQ), p(HIGH_MID_GAIN), p(MID_Q)),
                    band(EqKind::HighShelf, p(HIGH_FREQ), p(HIGH_GAIN), FLAT_Q),
                ],
                0.0,
            );
            for f in [30.0, 100.0, 400.0, 1_000.0, 3_000.0, 9_000.0] {
                #[allow(clippy::cast_possible_truncation)]
                let was = f64::from(response_db(&old, f as f32, 48_000.0));
                let now = device.curve_db_at(f).expect("it draws");
                assert!(
                    (was - now).abs() < 0.01,
                    "at {f} Hz it drew {was:.3} and draws {now:.3}"
                );
            }
        }
    }

    #[test]
    fn channel_strip_shelves_and_bells_land_where_the_panel_draws_them() {
        for family in 0..8 {
            #[allow(clippy::cast_precision_loss)]
            let mut device = strip(&[
                (EQ_FAMILY, family as f64),
                (LOW_GAIN, 6.0),
                (HIGH_MID_GAIN, -8.0),
                (HIGH_MID_FREQ, 3_000.0),
                (GRAPHIC + 3, 5.0),
                (GRAPHIC + 7, -6.0),
            ]);
            for probe in [60.0, 250.0, 3_000.0, 12_000.0] {
                let drawn = device.curve_db_at(probe).expect("it draws a curve");
                let measured = measure_db_at(device.as_mut(), probe, 48_000.0);
                assert!(
                    (measured - drawn).abs() < 0.15,
                    "family {family} at {probe} Hz: the panel draws {drawn:.3} and the audio is \
                     {measured:.3}"
                );
            }
        }
    }

    #[test]
    fn the_two_channels_do_not_share_a_filter() {
        // ⛔ Feed silence to one side and a tone to the other — a shared filter leaks.
        let tone = sine(200.0, 0.5, 8_192, 48_000.0);
        let quiet = vec![0.0_f64; 8_192];
        for family in [0.0, 2.0, 7.0] {
            let mut device = strip(&[(EQ_FAMILY, family), (LOW_GAIN, 12.0), (GRAPHIC + 3, 6.0)]);
            let (left, right) = render_stereo(device.as_mut(), &tone, &quiet, 128);
            let leaked = right.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
            let passed = left.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
            assert!(passed > 0.4, "the tone did not come through: {passed}");
            assert!(
                leaked < 1e-12,
                "family {family}: the channels share state: {leaked}"
            );
        }
    }

    /// ⛔⛔ **TASK-629's Verify: proportional Q's bandwidth against gain.** The late console's
    /// bell measured where its curve falls to half its peak (in decibels): the bandwidth
    /// narrows as the gain rises, and is the analytic bandwidth of `proportional_q`'s Q at
    /// every gain (RBJ's peaking bell: half-gain bandwidth `BW = 2·asinh(1/(2Q))/ln 2` octaves).
    #[test]
    fn proportional_q_narrows_its_bandwidth_as_the_gain_rises() {
        let mut last = f64::INFINITY;
        for knob in [2.0, 5.0, 9.0, 13.0, 18.0] {
            let mut device = strip(&[
                (EQ_FAMILY, 2.0),
                (LOW_MID_GAIN, knob),
                (LOW_MID_FREQ, 1_000.0),
                (MID_Q, 1.0),
            ]);
            let gain = late_mid_gain(knob, 1.0);
            let q = proportional_q(1.0, gain);
            // ⛔ The one law (`devices::eq::proportional_q`): `q · 10^(|g| / 40)`.
            assert!(
                (q - 10f64.powf(gain.abs() / 40.0)).abs() < 1e-12,
                "{gain} dB: Q {q}"
            );
            // The drawn curve's half-gain points, either side.
            let half = gain / 2.0;
            let edge = |up: bool| {
                let mut f = 1_000.0_f64;
                while device.curve_db_at(f).expect("draws") > half {
                    f *= if up { 1.001 } else { 1.0 / 1.001 };
                }
                f
            };
            let measured_octaves = (edge(true) / edge(false)).log2();
            let analytic = 2.0 * (1.0 / (2.0 * q)).asinh() / core::f64::consts::LN_2;
            assert!(
                (measured_octaves - analytic).abs() < 0.03,
                "{gain:.1} dB: bandwidth {measured_octaves:.3} oct against {analytic:.3}"
            );
            assert!(
                measured_octaves < last,
                "{gain:.1} dB did not narrow: {measured_octaves:.3}"
            );
            last = measured_octaves;
            // And what it plays at the half-gain point is the curve's.
            let f = edge(true);
            let played = measure_db_at(device.as_mut(), f, 48_000.0);
            assert!(
                (played - half).abs() < 0.1,
                "{gain:.1} dB played {played:.2} at {f:.0}"
            );
        }
    }

    /// ⛔ **The proportional EQs: switched frequencies, stepped gains, mirror-image cuts** — a
    /// cut of the same step undoes a boost exactly.
    #[test]
    fn the_proportional_family_steps_and_mirrors() {
        let boost = strip(&[(EQ_FAMILY, 3.0), (LOW_MID_GAIN, 9.0), (LOW_MID_FREQ, 470.0)]);
        // 470 Hz snaps to 500 Hz; 9 on the ±18 knob is 6 dB on the ±12 steps.
        assert!((boost.curve_db_at(500.0).expect("draws") - 6.0).abs() < 0.01);
        let cut = strip(&[
            (EQ_FAMILY, 3.0),
            (LOW_MID_GAIN, -9.0),
            (LOW_MID_FREQ, 470.0),
        ]);
        let flat = strip(&[(EQ_FAMILY, 3.0)]);
        for f in [100.0, 300.0, 500.0, 900.0, 3_000.0] {
            // ⚠ Less the high-pass, which both carry.
            let sum = boost.curve_db_at(f).expect("draws") + cut.curve_db_at(f).expect("draws")
                - 2.0 * flat.curve_db_at(f).expect("draws");
            assert!(sum.abs() < 1e-6, "at {f} Hz boost and cut sum to {sum:e}");
        }
        assert!((proportional_step(4.0) - 2.0).abs() < 1e-12);
        assert!((proportional_step(-13.0) - -9.0).abs() < 1e-12);
        // ⛔ The one law's Q, the same for a boost and its cut: the set Q at 0 dB, twice it at
        // 12 dB (`q · 10^(|g| / 40)`).
        assert!((proportional_q(1.4, 0.0) - 1.4).abs() < 1e-12);
        assert!((proportional_q(1.0, 12.0) - 10f64.powf(0.3)).abs() < 1e-12);
        assert_eq!(
            proportional_q(1.0, 6.0).to_bits(),
            proportional_q(1.0, -6.0).to_bits()
        );
    }

    /// ⛔ **The early console's outer band turns to a bell, its width set by its frequency;
    /// the late console's shelf overshoots at its corner.**
    #[test]
    fn the_two_eras_shape_their_outer_bands_their_own_way() {
        let shelf = strip(&[(EQ_FAMILY, 1.0), (LOW_GAIN, 12.0), (LOW_FREQ, 100.0)]);
        let bell = strip(&[
            (EQ_FAMILY, 1.0),
            (LOW_GAIN, 12.0),
            (LOW_FREQ, 100.0),
            (LOW_SHAPE, 1.0),
        ]);
        let deep_shelf = shelf.curve_db_at(40.0).expect("draws");
        let deep_bell = bell.curve_db_at(20.0).expect("draws");
        // ⚠ ±16.5 dB as a shelf for the knob's ±18: 12 is 11, less a few tenths at 40 Hz.
        assert!(
            (deep_shelf - 10.7).abs() < 0.4,
            "the early shelf: {deep_shelf:.2}"
        );
        assert!(
            deep_bell < 6.0,
            "the early bell far below read {deep_bell:.2}"
        );
        let late = strip(&[(EQ_FAMILY, 2.0), (HIGH_GAIN, 12.0), (HIGH_FREQ, 4_000.0)]);
        // ⚠ An overshooting high shelf dips below 0 dB under its corner before it rises.
        let dip = [800.0, 1_200.0, 1_600.0, 2_000.0]
            .iter()
            .map(|f| late.curve_db_at(*f).expect("draws"))
            .fold(f64::MAX, f64::min);
        assert!(dip < -0.2, "the late shelf does not overshoot: {dip:.3}");
    }

    /// ⛔ **The mids' gain range grows as their Q narrows**: the knob at full is about 15 dB at
    /// the widest Q and 18 (the early console) or 20 (the late) at 3.5.
    #[test]
    fn the_mid_gain_range_grows_as_the_q_narrows() {
        for (family, narrow_db) in [(1.0, 18.0), (2.0, 20.0)] {
            let peak = |q: f64| {
                strip(&[
                    (EQ_FAMILY, family),
                    (LOW_MID_GAIN, 18.0),
                    (LOW_MID_FREQ, 1_000.0),
                    (MID_Q, q),
                ])
                .curve_db_at(1_000.0)
                .expect("draws")
            };
            let (wide, narrow) = (peak(0.2), peak(3.5));
            assert!(
                (wide - 15.1).abs() < 0.2,
                "family {family}: {wide:.2} dB at the widest Q"
            );
            assert!(
                (narrow - narrow_db).abs() < 0.2,
                "family {family}: {narrow:.2} at Q 3.5"
            );
        }
    }

    /// ⛔ **The ranges**: the low mid on its ÷3 range sits at a third of its knob, the high mid
    /// on its ×3 at three times.
    #[test]
    fn the_mid_ranges_divide_and_multiply_by_three() {
        let low = strip(&[
            (LOW_MID_GAIN, 6.0),
            (LOW_MID_FREQ, 600.0),
            (LOW_MID_RANGE, 1.0),
        ]);
        assert!((low.curve_db_at(200.0).expect("draws") - 6.0).abs() < 0.05);
        let high = strip(&[
            (HIGH_MID_GAIN, 6.0),
            (HIGH_MID_FREQ, 2_000.0),
            (HIGH_MID_RANGE, 1.0),
        ]);
        assert!((high.curve_db_at(6_000.0).expect("draws") - 6.0).abs() < 0.05);
    }

    /// Where a setting's drawn curve peaks, 200 Hz to 16 kHz on a 1/96-octave grid, and how high.
    fn drawn_peak(controls: &[(usize, f64)]) -> (f64, f64) {
        let mut device = strip(controls);
        // ⚠ One block designs it, so every point is read from its own design, not a fresh one.
        let quiet = [0.0; 64];
        let _ = render_stereo(device.as_mut(), &quiet, &quiet, 64);
        (0..=607)
            .map(|k| {
                let hz = 200.0 * 2f64.powf(f64::from(k) / 96.0);
                (hz, device.curve_db_at(hz).expect("draws"))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .expect("a grid")
    }

    /// ⛔⛔ **The class-A mid's six centres, each put on from the panel and played there.** The
    /// presets' finding (2026-11-15): the family's mid read only the low mid's knob, which stops
    /// at 2 kHz, so its 3.2, 4.8 and 7.2 kHz centres could not be had and six factory presets
    /// settled for 1.6 kHz. Each of the panel's two mid rows is swept end to end, on both of its
    /// range switches, with its gain up; every centre the drawn curve then peaks on is collected.
    /// Each of the six must be among them, and the audio must peak there at the boost it was set.
    ///
    /// ⚠ **The tolerance, 1/24 octave (2.9 %).** The nearest two centres (3.2 and 4.8 kHz, 4.8 and
    /// 7.2 kHz) are 0.585 octave apart, so a peak within 1/24 octave of one is seven times nearer
    /// it than the point halfway to its neighbour: it cannot be the neighbour's. The played peak
    /// is the vertex through the loudest three of seven tones a sixth of an octave apart. Its
    /// error is about a hundredth of an octave: the correlation's leakage (about 0.01 dB at
    /// 360 Hz) against the broad bell's fall of about 0.09 dB a sixth of an octave either side,
    /// and the bilinear transform's lean at 7.2 kHz moves it by 0.003 octave.
    #[test]
    fn the_class_a_mid_reaches_each_of_its_six_centres_from_the_panel() {
        const BOOST: f64 = 6.0;
        let spec = registry::find("channel_strip").expect("in the roster");
        let mut reached: Vec<(f64, Vec<(usize, f64)>)> = Vec::new();
        for (gain, freq, range) in [
            (LOW_MID_GAIN, LOW_MID_FREQ, LOW_MID_RANGE),
            (HIGH_MID_GAIN, HIGH_MID_FREQ, HIGH_MID_RANGE),
        ] {
            let (low, high) = (spec.params[freq].min, spec.params[freq].max);
            for switch in [0.0, 1.0] {
                for step in 0..=48 {
                    let hz = low * (high / low).powf(f64::from(step) / 48.0);
                    let controls =
                        vec![(EQ_FAMILY, 5.0), (gain, BOOST), (freq, hz), (range, switch)];
                    let (peak_hz, peak_db) = drawn_peak(&controls);
                    if peak_db > BOOST / 2.0 {
                        reached.push((peak_hz, controls));
                    }
                }
            }
        }
        let near = |a: f64, b: f64| (a / b).log2().abs() < 1.0 / 24.0;
        let missing: Vec<f64> = CLASS_A_MID_HZ
            .iter()
            .copied()
            .filter(|centre| !reached.iter().any(|(hz, _)| near(*hz, *centre)))
            .collect();
        assert!(
            missing.is_empty(),
            "the class-A mid cannot be put on {missing:?} Hz from the panel"
        );
        for centre in CLASS_A_MID_HZ {
            let (_, controls) = reached
                .iter()
                .find(|(hz, _)| near(*hz, centre))
                .expect("reached");
            let mut device = strip(controls);
            let played: Vec<(i32, f64)> = (-3..=3)
                .map(|k| {
                    let hz = centre * 2f64.powf(f64::from(k) / 6.0);
                    (k, measure_db_at(device.as_mut(), hz, GATE_RATE))
                })
                .collect();
            let loudest = played
                .iter()
                .enumerate()
                .max_by(|a, b| a.1 .1.total_cmp(&b.1 .1))
                .map(|(at, _)| at)
                .expect("seven tones");
            assert!(
                loudest > 0 && loudest < played.len() - 1,
                "{centre} Hz: the audio is loudest at the edge of its tones, {played:?}"
            );
            let (a, b, c) = (
                played[loudest - 1].1,
                played[loudest].1,
                played[loudest + 1].1,
            );
            let octaves = (f64::from(played[loudest].0) + 0.5 * (a - c) / (a - 2.0 * b + c)) / 6.0;
            assert!(
                octaves.abs() < 1.0 / 24.0,
                "{centre} Hz: the audio peaks {octaves:+.4} octave from it"
            );
            let at = measure_db_at(device.as_mut(), centre, GATE_RATE);
            assert!(
                (at - BOOST).abs() < 0.1,
                "{centre} Hz: it plays {at:.3} dB there, set {BOOST}"
            );
            let row = if controls[1].0 == LOW_MID_GAIN {
                "low mid"
            } else {
                "high mid"
            };
            println!(
                "{centre} Hz, on the {row} at {:.0} Hz: the audio peaks {octaves:+.4} octave from \
                 it and plays {at:.3} dB there",
                controls[2].1
            );
        }
    }

    /// ⛔⛔ **Every other family renders as it did before the class-A mid reached its upper
    /// centres (2026-11-15)**, and the class-A family too wherever its high mid is at 0 dB, as
    /// every setting saved before then has it. Each family renders the host signal at two
    /// settings: every band set on its normal ranges, and every band set on its other ranges with
    /// the split Q, the outer shapes and the console's seeded offsets. Pinned on the code before
    /// the change, one digest a family.
    ///
    /// ⚠ **The digest is of each sample rounded to f32**: 24 bits, about 144 dB under the sample.
    /// A last-bit difference between two platforms' maths libraries (Windows' and Linux's `sin`
    /// and `powf` are not one library) cannot fail it; any change to a sound does.
    #[test]
    fn the_other_families_render_as_they_did_before_the_class_a_mid_moved() {
        // ⛔ Rendered by the code before the change (453e3bcc), 2026-11-15.
        const PINNED: [u64; 8] = [
            0xca8e_0364_15eb_2761,
            0x0f7d_aca0_7ff4_ea69,
            0x5f4d_0833_a7fd_340b,
            0x3b29_a89e_eb0c_351c,
            0xedd8_94c8_af33_ed26,
            0x1b7e_6445_4d90_3e5e,
            0x791a_f8a8_011a_4fa9,
            0x37c3_f812_7794_fcd3,
        ];
        let (left, right) = crate::testing::host_signal(6_000);
        let mut digests = [0_u64; 8];
        for (family, digest) in digests.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let family_value = family as f64;
            let high_mid = if family == 5 { 0.0 } else { 3.5 };
            *digest = 0xcbf2_9ce4_8422_2325;
            for other_ranges in [0.0, 1.0] {
                let controls = [
                    (EQ_FAMILY, family_value),
                    (HIGH_PASS, 60.0),
                    (LOW_GAIN, 5.0),
                    (LOW_FREQ, 120.0),
                    (LOW_MID_GAIN, -4.0),
                    (LOW_MID_FREQ, 500.0),
                    (HIGH_MID_GAIN, high_mid),
                    (HIGH_MID_FREQ, 3_000.0),
                    (MID_Q, 1.3),
                    (HIGH_GAIN, -2.5),
                    (HIGH_FREQ, 9_000.0),
                    (GRAPHIC + 2, 4.0),
                    (GRAPHIC + 6, -3.0),
                    (LOW_MID_RANGE, other_ranges),
                    (HIGH_MID_RANGE, other_ranges),
                    (SPLIT_Q, other_ranges),
                    (HIGH_MID_Q, 2.2),
                    (LOW_SHAPE, other_ranges),
                    (HIGH_SHAPE, 2.0 * other_ranges),
                    (OUTER_Q, 1.5),
                    (CONSOLE, other_ranges),
                    (CONSOLE_CHANNEL, 7.0),
                ];
                let mut device = strip(&controls);
                let (l, r) = render_stereo(device.as_mut(), &left, &right, 480);
                for sample in l.iter().chain(&r) {
                    #[allow(clippy::cast_possible_truncation)]
                    let bits = (*sample as f32).to_bits();
                    for byte in bits.to_le_bytes() {
                        *digest = (*digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
                    }
                }
            }
        }
        let moved: Vec<String> = digests
            .iter()
            .zip(PINNED)
            .enumerate()
            .filter(|(_, (now, was))| **now != *was)
            .map(|(family, (now, was))| format!("family {family}: {now:#018x}, was {was:#018x}"))
            .collect();
        assert!(
            moved.is_empty(),
            "a family's sound moved:\n{}",
            moved.join("\n")
        );
    }

    /// ⛔ **A section left out still sounds through the console**: with the console on and
    /// every section at rest, its own flat colour is in the curve and in the sound.
    #[test]
    fn the_console_colours_the_flat_strip() {
        let plain = strip(&[]);
        let mut desk = strip(&[(CONSOLE, 2.0), (HISS, 0.0), (CROSSTALK, 0.0)]);
        let drawn =
            desk.curve_db_at(40.0).expect("draws") - plain.curve_db_at(40.0).expect("draws");
        assert!(
            drawn > 0.1,
            "the console's colour drew {drawn:.3} dB at 40 Hz"
        );
        let played = crate::testing::measure_db_at_level(desk.as_mut(), 1_000.0, GATE_RATE, -60.0);
        let expected = desk.curve_db_at(1_000.0).expect("draws");
        assert!(
            (played - expected).abs() < 0.05,
            "it played {played:.3} and draws {expected:.3}"
        );
    }

    /// ⛔ **The filters' slopes**, the low resonance's lift and the low-pass off at its stop.
    #[test]
    fn the_filters_cut_at_their_slopes() {
        let fall = |slope: f64| {
            let device = strip(&[(HIGH_PASS, 400.0), (HP_SLOPE, slope)]);
            device.curve_db_at(100.0).expect("draws") - device.curve_db_at(50.0).expect("draws")
        };
        for (slope, expected) in [(0.0, 12.0), (1.0, 18.0), (2.0, 6.0), (3.0, 24.0)] {
            let got = fall(slope);
            assert!(
                (got - expected).abs() < 1.0,
                "slope {slope}: {got:.2} dB an octave"
            );
        }
        for (choice, lift) in [(1.0, 2.0), (2.0, 4.0)] {
            let device = strip(&[(HIGH_PASS, 60.0), (LOW_RESONANCE, choice)]);
            let peak = [70.0, 80.0, 90.0, 100.0, 120.0, 140.0]
                .iter()
                .map(|f| device.curve_db_at(*f).expect("draws"))
                .fold(f64::MIN, f64::max);
            assert!(
                (peak - lift).abs() < 0.4,
                "low resonance {choice}: peak {peak:.2}"
            );
        }
        // ⚠ Two and four corners up, well under Nyquist, where the bilinear warp adds little.
        let lp = strip(&[(LOW_PASS, 1_000.0), (LP_SLOPE, 3.0)]);
        let fall =
            lp.curve_db_at(2_000.0).expect("draws") - lp.curve_db_at(4_000.0).expect("draws");
        assert!(
            (fall - 24.0).abs() < 2.0,
            "the 24 dB/oct low-pass fell {fall:.2}"
        );
        let off = strip(&[]);
        assert!(off.curve_db_at(18_000.0).expect("draws").abs() < 0.01);
    }

    /// ⛔ **Section Order names all 120 orders**, the console default among them.
    #[test]
    fn every_section_order_is_a_permutation() {
        let mut seen = std::collections::BTreeSet::new();
        for code in 0..120 {
            #[allow(clippy::cast_precision_loss)]
            let order = order_of(code as f64);
            let mut sorted = order;
            sorted.sort_unstable();
            assert_eq!(sorted, [0, 1, 2, 3, 4], "{code}: {order:?}");
            seen.insert(order);
        }
        assert_eq!(seen.len(), 120);
        assert_eq!(
            order_of(48.0),
            [DYNAMICS, FILTERS, EQ, DYN_BANDS, SATURATION]
        );
    }

    /// ⛔ **The order is heard**: saturation before a cut and after it are two sounds.
    #[test]
    fn the_section_order_changes_the_sound() {
        let tone = sine(100.0, 0.5, 24_000, GATE_RATE);
        let render = |order: f64| {
            let mut device = strip(&[
                (SECTION_ORDER, order),
                (SAT_AMOUNT, 80.0),
                (SAT_CHARACTER, 2.0),
                (LOW_GAIN, -12.0),
            ]);
            render_stereo(device.as_mut(), &tone, &tone, 256).0
        };
        // 0 is filters, EQ, dynamics, bands, saturation; 119 its reverse.
        let a = render(0.0);
        let b = render(119.0);
        let apart = a[12_000..]
            .iter()
            .zip(&b[12_000..])
            .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()));
        assert!(apart > 0.01, "the order changed nothing: {apart}");
    }

    /// ⛔ **The compressor's static curve is the gain computer's** — a steady tone well over
    /// the threshold settles at the curve's figure, for each character.
    #[test]
    fn the_compressor_settles_on_the_gain_computers_curve() {
        for character in [0.0, 2.0, 3.0, 5.0] {
            let tone = sine(1_000.0, 0.5, 96_000, GATE_RATE);
            let mut device = strip(&[
                (COMP_ON, 1.0),
                (COMP_CHARACTER, character),
                (COMP_THRESHOLD, -20.0),
                (COMP_RATIO, 4.0),
                (COMP_AUTO_MAKEUP, 0.0),
                (COMP_RELEASE, 100.0),
            ]);
            let _ = render_stereo(device.as_mut(), &tone, &tone, 480);
            let reduction = device.reduction_db().expect("it compresses");
            assert!(
                reduction < -5.0,
                "character {character}: only {reduction:.2} dB"
            );
            let mut out = [0.0_f32; READINGS];
            assert!(device.readings(&mut out));
            assert!((f64::from(out[reading::COMPRESSOR]) - reduction).abs() < 1e-3);
        }
    }

    /// ⛔ **Auto make-up from threshold and ratio**, and the parallel mix: at 0 % the dry.
    #[test]
    fn auto_makeup_and_mix() {
        let tone = sine(1_000.0, 0.05, 48_000, GATE_RATE);
        let mut device = strip(&[(COMP_ON, 1.0), (COMP_THRESHOLD, -30.0), (COMP_RATIO, 4.0)]);
        let (left, _) = render_stereo(device.as_mut(), &tone, &tone, 480);
        let out = crate::testing::magnitude_at(&left[24_000..], 1_000.0, GATE_RATE);
        assert!(out > 0.05, "auto make-up did not lift a quiet tone: {out}");
        let mut dry = strip(&[(COMP_ON, 1.0), (COMP_THRESHOLD, -30.0), (COMP_MIX, 0.0)]);
        let (left, _) = render_stereo(dry.as_mut(), &tone, &tone, 480);
        let mut plain = strip(&[]);
        let (unprocessed, _) = render_stereo(plain.as_mut(), &tone, &tone, 480);
        for (a, b) in left.iter().zip(&unprocessed) {
            assert!((a - b).abs() < 1e-12, "a 0 % mix was not the dry signal");
        }
    }

    /// ⛔ **The gate: hysteresis stops chatter, the floor is the range, invert plays what it
    /// takes away.** A tone decaying through the threshold opens it once and closes it once.
    #[test]
    fn the_gate_holds_open_through_its_hysteresis_and_floors_at_its_range() {
        let n = 96_000;
        let decaying: Vec<f64> = (0..n)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f64 / GATE_RATE;
                // 0.3 falling 40 dB over two seconds, with a ripple that crosses a bare
                // threshold back and forth.
                let envelope = 0.3 * 10f64.powf(-t);
                let ripple = 1.0 + 0.2 * (core::f64::consts::TAU * 7.0 * t).sin();
                envelope * ripple * (core::f64::consts::TAU * 500.0 * t).sin()
            })
            .collect();
        let count_closes = |hysteresis: f64| {
            let mut device = strip(&[
                (GATE_ON, 1.0),
                (GATE_MODE, 1.0),
                (GATE_THRESHOLD, -30.0),
                (GATE_HYSTERESIS, hysteresis),
                (GATE_RANGE, 40.0),
                (GATE_RELEASE, 5.0),
            ]);
            let mut closes = 0;
            let mut was_open = None;
            let mut out = Vec::new();
            for chunk in decaying.chunks(240) {
                let (l, _) = render_stereo(device.as_mut(), chunk, chunk, 240);
                out.extend(l);
                let open = device.reduction_db().expect("it gates") > -20.0;
                if was_open == Some(true) && !open {
                    closes += 1;
                }
                was_open = Some(open);
            }
            (closes, out)
        };
        let (chatter, _) = count_closes(0.0);
        let (steady, out) = count_closes(6.0);
        assert!(
            chatter > 1,
            "a bare threshold did not chatter ({chatter}): the test is blind"
        );
        assert_eq!(steady, 1, "6 dB of hysteresis still chattered");
        // The floor: closed, the tone is 40 dB down, never more.
        let tail_in = decaying[n - 4_800..]
            .iter()
            .fold(0.0_f64, |m, x| m.max(x.abs()));
        let tail_out = out[n - 4_800..].iter().fold(0.0_f64, |m, x| m.max(x.abs()));
        let floor = 20.0 * (tail_out / tail_in).log10();
        assert!((floor - -40.0).abs() < 1.0, "the floor is {floor:.2} dB");
        // Invert: what it would take away, plus what it leaves, is the whole.
        let mut inverted = strip(&[
            (GATE_ON, 1.0),
            (GATE_THRESHOLD, -30.0),
            (GATE_INVERT, 1.0),
            (GATE_RANGE, 60.0),
        ]);
        let mut straight = strip(&[(GATE_ON, 1.0), (GATE_THRESHOLD, -30.0), (GATE_RANGE, 60.0)]);
        let (a, _) = render_stereo(inverted.as_mut(), &decaying, &decaying, 480);
        let (b, _) = render_stereo(straight.as_mut(), &decaying, &decaying, 480);
        // ⚠ Against the strip without its gate: both paths share its high-pass.
        let mut plain = strip(&[]);
        let (whole, _) = render_stereo(plain.as_mut(), &decaying, &decaying, 480);
        for i in 0..n {
            assert!((a[i] + b[i] - whole[i]).abs() < 1e-9, "at {i}");
        }
    }

    /// ⛔ **The external key drives the dynamics**: silence on the key, no compression; a loud
    /// key, the strip's own quiet tone ducked.
    #[test]
    fn the_external_key_drives_the_dynamics() {
        let mut device = strip(&[
            (COMP_ON, 1.0),
            (COMP_THRESHOLD, -30.0),
            (COMP_RATIO, 10.0),
            (EXTERNAL_KEY, 1.0),
            (COMP_AUTO_MAKEUP, 0.0),
        ]);
        assert!(device.takes_key());
        let tone = sine(1_000.0, 0.05, 512, GATE_RATE);
        let loud = sine(100.0, 0.8, 512, GATE_RATE);
        let quiet = vec![0.0; 512];
        let run = |device: &mut Box<dyn StockDevice>, key: &[f64]| {
            let mut last = Vec::new();
            for _ in 0..40 {
                let mut lanes = [tone.clone(), tone.clone()];
                let [l, r] = &mut lanes;
                let mut block = Block {
                    lanes: [l.as_mut_slice(), r.as_mut_slice()],
                    notes: &[],
                    context: Context::default(),
                };
                device.process_keyed(&mut block, [key, key]);
                last = lanes[0].clone();
            }
            last.iter().fold(0.0_f64, |m, x| m.max(x.abs()))
        };
        let unkeyed = run(&mut device, &quiet);
        device.reset();
        let keyed = run(&mut device, &loud);
        assert!(
            (unkeyed - 0.05).abs() < 0.002,
            "a silent key moved the tone: {unkeyed}"
        );
        assert!(keyed < 0.02, "a loud key did not duck the tone: {keyed}");
    }

    /// ⛔ **Key listen plays the compressor's key** — its high-pass heard, not the audio.
    #[test]
    fn key_listen_plays_the_filtered_key() {
        let low = sine(50.0, 0.5, 48_000, GATE_RATE);
        let mut device = strip(&[(COMP_ON, 1.0), (KEY_LISTEN, 1.0), (COMP_KEY_HP, 400.0)]);
        let (left, _) = render_stereo(device.as_mut(), &low, &low, 480);
        let heard = crate::testing::magnitude_at(&left[24_000..], 50.0, GATE_RATE);
        assert!(heard < 0.05, "the listen let the 50 Hz through: {heard}");
    }

    /// ⛔ **EQ in the key**: the EQ moved out of the audio (the curve flat) and into the key.
    #[test]
    fn the_eq_moves_into_the_key() {
        let device = strip(&[(LOW_GAIN, 12.0), (EQ_TO_KEY, 2.0)]);
        assert!(device.curve_db_at(40.0).expect("draws").abs() < 0.5);
        let device = strip(&[(LOW_GAIN, 12.0)]);
        assert!(device.curve_db_at(40.0).expect("draws") > 10.0);
    }

    /// ⛔ **A dynamic band cuts its band only while it is over its threshold.**
    #[test]
    fn a_dynamic_band_cuts_only_over_its_threshold() {
        let quiet = sine(250.0, 0.01, 48_000, GATE_RATE);
        let loud = sine(250.0, 0.5, 48_000, GATE_RATE);
        let controls = [(DYN1, 1.0), (DYN1 + 4, -30.0), (DYN1 + 5, 12.0)];
        let level = |x: &[f64]| {
            let mut device = strip(&controls);
            let (l, _) = render_stereo(device.as_mut(), x, x, 480);
            crate::testing::magnitude_at(&l[24_000..], 250.0, GATE_RATE)
        };
        let q = 20.0 * (level(&quiet) / 0.01).log10();
        let l = 20.0 * (level(&loud) / 0.5).log10();
        assert!(q.abs() < 0.1, "a quiet band was cut {q:.2} dB");
        assert!(l < -6.0, "a loud band was cut only {l:.2} dB");
        assert!(l > -12.5, "a loud band was cut past its range: {l:.2} dB");
    }

    /// ⛔ **The saturation's four characters**: unity when quiet, harmonics when hit, the even
    /// one's second harmonic over its third.
    #[test]
    fn the_saturation_characters_are_four() {
        let tone = sine(500.0, 0.5, 48_000, GATE_RATE);
        let harmonics = |character: f64, amount: f64| {
            let mut device = strip(&[(SAT_CHARACTER, character), (SAT_AMOUNT, amount)]);
            let (left, _) = render_stereo(device.as_mut(), &tone, &tone, 480);
            let tail = &left[24_000..];
            (
                crate::testing::magnitude_at(tail, 1_000.0, GATE_RATE),
                crate::testing::magnitude_at(tail, 1_500.0, GATE_RATE),
            )
        };
        let mut spectra = Vec::new();
        for character in 0..4 {
            #[allow(clippy::cast_precision_loss)]
            let (h2, h3) = harmonics(character as f64, 70.0);
            assert!(h2 + h3 > 1e-3, "character {character} made nothing");
            // ⚠ The characters' signatures at a working level: hit hard, everything is odd.
            #[allow(clippy::cast_precision_loss)]
            spectra.push(harmonics(character as f64, 20.0));
            let mut quiet = strip(&[(SAT_CHARACTER, character as f64), (SAT_AMOUNT, 70.0)]);
            let db = crate::testing::measure_db_at_level(quiet.as_mut(), 1_000.0, GATE_RATE, -60.0);
            assert!(
                db.abs() < 0.1,
                "character {character} moved a quiet tone {db:.3} dB"
            );
        }
        assert!(
            spectra[1].0 > spectra[1].1,
            "the even character: {:?}",
            spectra[1]
        );
        assert!(
            spectra[0].1 > 10.0 * spectra[0].0,
            "the odd character: {:?}",
            spectra[0]
        );
    }

    /// ⛔⛔ **TASK-629's Verify: the seeded variation identical across runs** — and different
    /// channel numbers different channels, a matched pair one channel twice, D5's offsets
    /// small (a fraction of a decibel), and nothing at all with the console off.
    #[test]
    fn the_seeded_variation_is_identical_across_runs() {
        let n = 24_000;
        let x = sine(1_000.0, 0.2, n, GATE_RATE);
        let controls = |channel: f64, matched: f64| {
            vec![
                (CONSOLE, 1.0),
                (CONSOLE_CHANNEL, channel),
                (MATCHED_PAIR, matched),
                (EQ_FAMILY, 2.0),
                (LOW_MID_GAIN, 6.0),
                (LOW_MID_FREQ, 900.0),
                (HISS, 0.0),
            ]
        };
        let render = |c: &[(usize, f64)]| {
            let mut device = strip(c);
            render_stereo(device.as_mut(), &x, &x, 300)
        };
        let first = render(&controls(12.0, 0.0));
        let again = render(&controls(12.0, 0.0));
        assert_eq!(first, again, "one channel rendered twice differs");
        let (l, r) = &first;
        let sides = l
            .iter()
            .zip(r)
            .fold(0.0_f64, |m, (a, b)| m.max((a - b).abs()));
        assert!(
            (1e-5..0.02).contains(&sides),
            "the two sides differ by {sides}"
        );
        let other = render(&controls(13.0, 0.0));
        assert_ne!(first.0, other.0, "two channel numbers are one channel");
        let (ml, mr) = render(&controls(12.0, 1.0));
        assert_eq!(ml, mr, "a matched pair's sides differ");
        // Small: the curve of two channels apart by a fraction of a decibel.
        let a = strip(&controls(1.0, 1.0))
            .curve_db_at(900.0)
            .expect("draws");
        let b = strip(&controls(2.0, 1.0))
            .curve_db_at(900.0)
            .expect("draws");
        assert!((1e-4..0.5).contains(&(a - b).abs()), "{a:.4} and {b:.4}");
        // And the console off: no variation, the sides alike.
        let mut off = controls(12.0, 0.0);
        off[0].1 = 0.0;
        let (ol, or) = render(&off);
        assert_eq!(ol, or, "with the console off the sides still differ");
    }

    /// ⛔⛔ **TASK-629: two tracks never match exactly** — at its Auto (the default) `Console
    /// Channel` is the channel the instance's identity picks (`StockDevice::set_identity`, the
    /// project's `DeviceId`): two new strips are two channels, one strip built again from its
    /// saved identity the same channel (every run and render); a channel chosen outranks it; with
    /// no identity (a preview) it is channel 1.
    #[test]
    fn every_new_strip_is_its_own_channel_and_the_same_on_every_run() {
        let x = sine(1_000.0, 0.2, 12_000, GATE_RATE);
        let base = [
            (CONSOLE, 1.0),
            (EQ_FAMILY, 2.0),
            (LOW_MID_GAIN, 6.0),
            (LOW_MID_FREQ, 900.0),
        ];
        let render = |identity: Option<[u8; 16]>, extra: &[(usize, f64)]| {
            let mut controls = base.to_vec();
            controls.extend_from_slice(extra);
            let mut device = strip(&controls);
            if let Some(identity) = identity {
                device.set_identity(identity);
            }
            render_stereo(device.as_mut(), &x, &x, 300)
        };
        let channel_of = |identity: [u8; 16]| 1 + identity_seed(identity) % CONSOLE_CHANNELS;
        assert_eq!(
            strip(&[]).param(CONSOLE_CHANNEL),
            0.0,
            "Auto is not the default"
        );
        let a = [0x5A_u8; 16];
        // Another identity whose channel is another channel (1 in 96 share one).
        let b = (0..=255_u8)
            .map(|k| {
                let mut b = a;
                b[3] = k;
                b
            })
            .find(|b| channel_of(*b) != channel_of(a))
            .expect("another channel");
        let first = render(Some(a), &[]);
        assert_eq!(
            first,
            render(Some(a), &[]),
            "one identity rendered twice differs"
        );
        assert_ne!(
            first.0,
            render(Some(b), &[]).0,
            "two identities, one channel"
        );
        // Auto IS a channel of the 96: chosen by hand, the same sound.
        #[allow(clippy::cast_precision_loss)]
        let chosen = render(None, &[(CONSOLE_CHANNEL, channel_of(a) as f64)]);
        assert_eq!(first, chosen, "Auto is not the channel it picked");
        // A channel chosen outranks the identity; none at all is channel 1.
        assert_eq!(
            render(Some(b), &[(CONSOLE_CHANNEL, 40.0)]),
            render(None, &[(CONSOLE_CHANNEL, 40.0)]),
            "a chosen channel moved with the identity"
        );
        assert_eq!(
            render(None, &[]),
            render(None, &[(CONSOLE_CHANNEL, 1.0)]),
            "with no identity Auto is not channel 1"
        );
    }

    /// ⛔ **The console's drive: more harmonics as it rises, the level handed back**; the mic
    /// input more again; the Distortion control sets the harmonics at the nominal level.
    #[test]
    fn the_console_drive_colours_and_keeps_its_level() {
        let tone = sine(200.0, 0.126, 48_000, GATE_RATE);
        let measure = |controls: &[(usize, f64)]| {
            let mut device = strip(controls);
            let (l, _) = render_stereo(device.as_mut(), &tone, &tone, 480);
            let tail = &l[24_000..];
            let fundamental = crate::testing::magnitude_at(tail, 200.0, GATE_RATE);
            let harmonics = (crate::testing::magnitude_at(tail, 400.0, GATE_RATE).powi(2)
                + crate::testing::magnitude_at(tail, 600.0, GATE_RATE).powi(2))
            .sqrt();
            (fundamental, harmonics / fundamental)
        };
        let base = [
            (CONSOLE, 2.0),
            (HISS, 0.0),
            (CROSSTALK, 0.0),
            (MATCHED_PAIR, 1.0),
        ];
        let with = |extra: &[(usize, f64)]| {
            let mut c = base.to_vec();
            c.extend_from_slice(extra);
            measure(&c)
        };
        let (level, nominal) = with(&[]);
        assert!(
            (20.0 * (nominal).log10() - -60.0).abs() < 3.0,
            "THD at nominal {nominal:e}"
        );
        assert!(
            (level / 0.126 - 1.0).abs() < 0.05,
            "the console moved the level: {level}"
        );
        let (driven_level, driven) = with(&[(DRIVE, 12.0)]);
        assert!(
            driven > 3.0 * nominal,
            "drive did not colour: {driven:e} vs {nominal:e}"
        );
        assert!(
            (driven_level / 0.126 - 1.0).abs() < 0.1,
            "drive moved the level: {driven_level}"
        );
        let (_, mic) = with(&[(DRIVE, 12.0), (MIC_INPUT, 1.0)]);
        assert!(
            mic > driven,
            "the mic input did not cut the headroom: {mic:e}"
        );
        let (_, cleaner) = with(&[(THD, -90.0)]);
        assert!(
            cleaner < nominal / 10.0,
            "the Distortion control did nothing: {cleaner:e}"
        );
    }

    /// ⛔ **Noise and crosstalk** only while the track plays, and silence stays silence.
    #[test]
    fn the_console_noise_and_crosstalk_play_only_with_signal() {
        let silence = vec![0.0; 9_600];
        let mut device = strip(&[(CONSOLE, 1.0), (PREAMP_GAIN, 30.0)]);
        let (l, r) = render_stereo(device.as_mut(), &silence, &silence, 480);
        assert!(
            l.iter().chain(&r).all(|x| *x == 0.0),
            "a silent track hissed"
        );
        // A tone on the left alone: the right hears the crosstalk and the noise.
        let tone = sine(5_000.0, 0.5, 48_000, GATE_RATE);
        let quiet = vec![0.0; 48_000];
        let mut leaky = strip(&[(CONSOLE, 1.0), (HISS, 0.0)]);
        let (_, right) = render_stereo(leaky.as_mut(), &tone, &quiet, 480);
        let leak = crate::testing::magnitude_at(&right[24_000..], 5_000.0, GATE_RATE);
        let leak_db = 20.0 * (leak / 0.5).log10();
        assert!(
            (-90.0..-55.0).contains(&leak_db),
            "crosstalk at {leak_db:.1} dB"
        );
        let mut hissy = strip(&[(CONSOLE, 1.0), (CROSSTALK, 0.0), (PREAMP_GAIN, 30.0)]);
        let (_, right) = render_stereo(hissy.as_mut(), &tone, &quiet, 480);
        let rms = (right[24_000..].iter().map(|x| x * x).sum::<f64>() / 24_000.0).sqrt();
        let rms_db = 20.0 * rms.log10();
        assert!(
            (-80.0..-55.0).contains(&rms_db),
            "the noise floor at {rms_db:.1} dB"
        );
    }

    /// ⛔ **A section that is off costs nothing**, and the console off is today's strip:
    /// at its defaults the strip is its high-pass and nothing else.
    #[test]
    fn at_its_defaults_the_strip_is_its_high_pass_alone() {
        let x = sine(1_000.0, 0.3, 8_192, GATE_RATE);
        let mut device = strip(&[]);
        let (l, r) = render_stereo(device.as_mut(), &x, &x, 256);
        let mut hp = Svf::new(Band::high_pass(16.0, FLAT_Q), GATE_RATE);
        for i in 0..x.len() {
            let want = hp.process(x[i]);
            assert!(
                (l[i] - want).abs() < 1e-12 && (r[i] - want).abs() < 1e-12,
                "at {i}"
            );
        }
        assert_eq!(device.reduction_db(), None);
    }

    /// ⛔ **The monitor**: left alone, right alone, mono, side.
    #[test]
    fn the_monitor_plays_what_it_says() {
        let a = sine(300.0, 0.4, 4_096, GATE_RATE);
        let b = sine(900.0, 0.2, 4_096, GATE_RATE);
        let run = |monitor: f64| {
            let mut device = strip(&[(MONITOR, monitor), (HIGH_PASS, 16.0)]);
            render_stereo(device.as_mut(), &a, &b, 256)
        };
        let (l, r) = run(5.0);
        for i in 0..l.len() {
            assert!(
                (l[i] - r[i]).abs() < 1e-15,
                "the side monitor is not on both sides"
            );
        }
        let (l, _) = run(3.0);
        let (_, r_stereo) = run(0.0);
        assert_eq!(l, r_stereo, "Right did not play the right channel");
    }

    #[test]
    fn input_trim_and_polarity() {
        let x = sine(1_000.0, 0.2, 4_096, GATE_RATE);
        let mut device = strip(&[(INPUT_TRIM, 6.0), (POLARITY, 1.0)]);
        let (l, _) = render_stereo(device.as_mut(), &x, &x, 256);
        let mut plain = strip(&[]);
        let (p, _) = render_stereo(plain.as_mut(), &x, &x, 256);
        let g = level::from_db(6.0);
        for i in 0..x.len() {
            assert!((l[i] + g * p[i]).abs() < 1e-9, "at {i}");
        }
    }
}
