// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Saturator
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ **The multiband saturator** (TASK-641; the owner's answer to TASK-640: this device takes
// the multiband saturation). Up to six bands at movable crossovers, minimum or linear phase;
// in each band one of thirty-five styles — or a blend of four of them across an X/Y pad — with
// its own drive, feedback ringing at a frequency, a dynamics knob, a tilt before and a tone
// after, mix, level and balance, on, solo and mute. Around the bands: input and pan, mid/side,
// a convolution stage of four impulses blended (made in code, or the producer's own file), a
// resonant low-pass that sings past full resonance, an air stage (a dynamic exciter on the upper
// mids and the top octave), a measured level match, a limiter, output and mix. And every
// continuous control a target of fifty modulation slots fed by four step LFOs, two envelope
// generators, two followers, two MIDI sources and six macros.
//
// ⛔ **At its defaults it is the device it was** — one band, the Harmonics style, which is the
// Chebyshev basis below operation for operation (`at_its_defaults_it_renders_what_it_always_did`).

mod controls;
mod crossover;
mod styles;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(super) use controls::COUNT;
pub(crate) use controls::{PARAMS, SAMPLE_SLOTS};

use std::sync::Arc;

use crate::convolve::{Convolver, Impulse};
use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::drive::kernels::{Kernel, Law, Stage as KernelStage};
use crate::devices::{bound_feedback, DryPath, Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Coefficients, Shape, Svf};
use crate::level;
use crate::oversample::Oversampler;
use crate::sample::SampleData;

use crate::devices::mod_matrix::{self, Modulation, Step, LEVELS, STEPS};
use controls::{
    band, AIR_BODY, AIR_LINK, AIR_ON, AIR_TOP, AUTO_GAIN, BANDS, BIAS, B_BALANCE, B_BASS,
    B_BLEND_X, B_BLEND_Y, B_CHARACTER, B_DRIVE, B_DRIVE_BALANCE, B_DYNAMICS, B_FEEDBACK,
    B_FEEDBACK_FREQ, B_LEVEL, B_MID, B_MIX, B_MUTE, B_ON, B_PRESENCE, B_SOLO, B_STYLE, B_STYLE_B,
    B_STYLE_C, B_STYLE_D, B_TILT, B_TILT_FREQ, B_TREBLE, CHANNELS as CHANNEL_MODE, CONVOLUTION,
    CONVOLUTION_MIX, CONVOLUTION_WIDTH, CONVOLUTION_X, CONVOLUTION_Y, CROSSOVER_1, CROSSOVER_MODE,
    DRIVE, DYNAMICS, ENDLESS, FIFTH, FILTER_CUTOFF, FILTER_DRIVE, FILTER_ON, FILTER_RESONANCE,
    INPUT, LIMITER, MAX_BANDS, MIX, ORDER, OUTPUT, OVERSAMPLE, PAN, SECOND, SEVENTH, SLOPE, THIRD,
    TONE,
};
use crossover::Splitter;
use styles::{Corner, CornerSettings, HarmonicsSettings, FACTORS, HARMONICS, STYLES, TICK};

/// Where the input's level sits in what a tick heard ([`Saturator::heard`]), as the followers'
/// and the envelopes' selectors name it: Input, Side Chain, Band 1 … Band 6.
const HEARD_INPUT: usize = 0;
/// The side chain's.
const HEARD_SIDE: usize = 1;
/// The first band's; the rest follow.
const HEARD_BANDS: usize = 2;
const _: () = assert!(HEARD_BANDS + MAX_BANDS == LEVELS);

/// The flat Q every simple filter here uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// ⛔ **How fast the normalising level follows the signal** — the Harmonics style's.
///
/// ⚠ Slow, and deliberately: it has to be steady enough that the harmonic mix
/// does not move with every cycle, and quick enough to follow a performance.
/// Per sample rather than per block, so a fade does not step.
const SATURATOR_LEVEL_DECAY: f64 = 0.9995;

/// ⛔ **The Chebyshev polynomials of the first kind, to the ninth order.**
///
/// ▶ **This is the Harmonics style, and it is why it is not a waveshaper.**
/// `Tₙ(cos θ) = cos(nθ)` — feed a Chebyshev polynomial a sine and the *n*th one
/// answers the *n*th harmonic and nothing else. So a weighted sum of them
/// produces exactly the harmonic mix the weights ask for, which is what lets a
/// producer dial the second and the fifth independently.
///
/// ⚠ A curve — a `tanh`, a clipper, a fold — gives whatever mix falls out of its
/// shape, and the only control anybody has over it is "more". That is the
/// difference § 2's realism note names.
#[cfg(test)]
fn chebyshev(order: usize, x: f64) -> f64 {
    // ⚠ The recurrence rather than the closed form: `cos(n·acos x)` is only
    // valid for `|x| ≤ 1` and a signal is not.
    let mut previous = 1.0;
    let mut current = x;
    if order == 0 {
        return previous;
    }
    for _ in 1..order {
        let next = 2.0 * x * current - previous;
        previous = current;
        current = next;
    }
    current
}

/// The orders the Harmonics style's four controls weight, in panel order.
const SATURATOR_ORDERS: [usize; 4] = [2, 3, 5, 7];

/// ⛔ **The weighted basis, set up once a tick.**
///
/// ⚠ Everything here but the input depends on the four weights and the Bias
/// alone, so it is solved when the tick starts — the resting value and the
/// normaliser used to be re-solved for every OVERSAMPLED sample, eight times a
/// base sample, for numbers that cannot change inside a block.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SaturatorBasis {
    /// The four controls, as weights.
    weights: [f64; 4],
    /// The offset, before the basis.
    bias: f64,
    /// The highest order with a weight, so the recurrence stops there.
    top: usize,
    /// ⛔ **What the basis answers for SILENCE** — taken back off.
    rest: f64,
    /// What the weighted sum is divided by.
    total: f64,
}

impl SaturatorBasis {
    /// The basis `weights` and `bias` describe.
    pub(crate) fn new(weights: [f64; 4], bias: f64) -> Self {
        // ⛔ **What the shape answers for SILENCE, taken back off.**
        //
        // ▶ With a Bias set, the basis answers a non-zero number for a zero
        // input — `T₂(0.4)` is not nothing — so a silent track comes out with a
        // DC offset on it. The blocker removes it eventually; eventually is not
        // the same as never, and `silence_in_silence_out` is the gate that says
        // so. Subtracting the resting value — solved once a block, because it
        // depends on nothing that moves inside one — makes the answer exact.
        let rest = {
            let mut resting = bias;
            for (index, order) in SATURATOR_ORDERS.into_iter().enumerate() {
                if weights[index].abs() > 1e-9 {
                    resting += weights[index] * resting_term(order, bias);
                }
            }
            resting
        };
        let total: f64 = 1.0 + weights.iter().map(|w| w.abs()).sum::<f64>();
        let top = SATURATOR_ORDERS
            .into_iter()
            .zip(weights)
            .filter(|(_, weight)| weight.abs() > 1e-9)
            .map(|(order, _)| order)
            .max()
            .unwrap_or(1);
        Self {
            weights,
            bias,
            top,
            rest,
            total,
        }
    }

    /// ⛔ **The weighted basis, normalised.**
    ///
    /// ⚠ The fundamental is always there at unity — a saturator that could
    /// turn its own input off would be a ring modulator. What the four controls
    /// set is what is added to it.
    ///
    /// ⚠ **One run of the recurrence for all four orders**: every `Tₙ` here is
    /// the value [`resting_term`] answers, step for step, so the sum is the same
    /// to the bit.
    ///
    /// ⛔⛔ **Never handed more than ±1** (SAFETY, the M13 libraries' fault, 2026-11-15). The
    /// signal comes in normalised by its level at the base rate, and at the oversampled rate an
    /// onset's samples overshoot it — as does a Bias pushing a loud signal past the top. Past ±1
    /// a Chebyshev polynomial is no longer a harmonic but a cliff (`T₇(1.5) = 421`; the old
    /// bound was ±1.5), and a sung phrase at −6 dBFS with the seventh at 30 % came out at
    /// +26.7 dBFS. Within ±1 every `Tₙ` is within ±1, so the answer is under twice the level the
    /// signal was normalised by (`the_harmonics_style_never_rises_past_its_ceiling`). ⚠ Where
    /// the input was within ±1 — every steady tone — nothing moves; past it, the top is held
    /// flat, where `Tₙ(±1)` meets it.
    pub(crate) fn shape(&self, x: f64) -> f64 {
        let driven = (x + self.bias).clamp(-1.0, 1.0);
        let mut sum = driven;
        let mut previous = 1.0;
        let mut current = driven;
        let mut slot = 0;
        for order in 2..=self.top {
            let next = 2.0 * driven * current - previous;
            previous = current;
            current = next;
            if order == SATURATOR_ORDERS[slot] {
                if self.weights[slot].abs() > 1e-9 {
                    sum += self.weights[slot] * current;
                }
                slot += 1;
            }
        }
        (sum - self.rest) / self.total
    }
}

/// `Tₙ(x)` by the recurrence — what the basis rests at. ⚠ The same steps as `chebyshev`.
fn resting_term(order: usize, x: f64) -> f64 {
    let mut previous = 1.0;
    let mut current = x;
    if order == 0 {
        return previous;
    }
    for _ in 1..order {
        let next = 2.0 * x * current - previous;
        previous = current;
        current = next;
    }
    current
}

/// How many corners a band blends.
const CORNERS: usize = 4;

/// ⛔ **One band on one channel**: its four corners, its loop, its dynamics and its tone.
#[derive(Clone, Debug, Default)]
struct Lane {
    /// The four styles of its blend.
    corners: [Corner; CORNERS],
    /// Which corners played last tick.
    live: [bool; CORNERS],
    /// Each corner's output this tick.
    out: [[f64; TICK]; CORNERS],
    /// The band's own input, delayed to its output — for its mix, and for when it is off.
    dry: DryPath,
    /// Its output, for the feedback loop to read.
    ring: Option<DelayLine>,
    /// The loop's band-pass, where it rings.
    resonator: Svf,
    /// The loop's gate: how much input there is to keep it going.
    gate: f64,
    /// The dynamics knob's detector.
    detector: Option<Follower>,
    /// The tilt before the drive: a low shelf and a high shelf.
    tilt: [Svf; 2],
    /// The tone after it: bass, mid, treble, presence.
    tone: [Svf; 4],
    /// The loudest it was this tick, for the face.
    peak: f64,
}

/// What one band does this tick, both channels' worth.
#[derive(Clone, Copy, Debug, Default)]
struct BandSet {
    /// Whether it sounds at all (mute and solo applied).
    sounds: bool,
    /// Whether it is processed (off passes it dry).
    on: bool,
    /// Each corner's style.
    styles: [usize; CORNERS],
    /// Each corner's weight.
    weights: [f64; CORNERS],
    /// The drive on each channel, in decibels.
    drive_db: [f64; CHANNELS],
    /// The character, in decibels.
    character_db: f64,
    /// Its mix, `0 ..= 1`.
    mix: f64,
    /// Its level and balance, as gains, per channel.
    gains: [f64; CHANNELS],
    /// The loop's amount, `0 ..= 1`.
    feedback: f64,
    /// The loop's delay past the tick, in samples.
    loop_delay: f64,
    /// The dynamics knob, `-1 ..= 1`.
    dynamics: f64,
    /// Whether the tilt and the tone are in use.
    tilted: bool,
    /// Whether the tone is.
    toned: bool,
    /// The tilt's designs.
    tilt: [Coefficients; 2],
    /// The tone's.
    tone: [Coefficients; 4],
    /// The loop's band-pass.
    resonator: Coefficients,
}

/// The post filter on one channel: the crate's SVF topology with its damping allowed past zero
/// and its band state saturated, so it sings at its cutoff when pushed — the self-oscillation
/// `filter::Svf` (Q held at 40) cannot reach.
#[derive(Clone, Copy, Debug, Default)]
struct Resonant {
    /// The first integrator.
    ic1: f64,
    /// The second.
    ic2: f64,
}

impl Resonant {
    /// One sample through: `g` the prewarped cutoff, `k` the damping (below zero it sings),
    /// `drive` its input gain.
    fn process(&mut self, x: f64, g: f64, k: f64, drive: f64) -> f64 {
        // ⚠ Multiplies and adds, never `mul_add` — a call into the C runtime on baseline
        // x86-64, here every sample of the post stage's 4× (TASK-655; `crate::filter::Svf`).
        let input = (drive * x).tanh() / drive.sqrt();
        let a1 = 1.0 / (g * (g + k) + 1.0);
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = input - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = a3 * v3 + (a2 * self.ic1 + self.ic2);
        // ⛔ The band state saturated: a loop past unity settles at a level, not at infinity.
        self.ic1 = crate::filter::flush_denormal(2.0 * (0.5 * (2.0 * v1 - self.ic1)).tanh());
        self.ic2 = crate::filter::flush_denormal(2.0 * v2 - self.ic2);
        if self.ic1.is_finite() && self.ic2.is_finite() {
            v2
        } else {
            self.ic1 = 0.0;
            self.ic2 = 0.0;
            0.0
        }
    }
}

/// The post stage's oversampling factor.
const POST_FACTOR: usize = 4;

/// ⛔⛔ **The post stage on one channel** — the resonant low-pass and the air, in one oversampled
/// pass over the whole lane: the filter's own drive and the exciter's curve are anti-aliased, and
/// the air lines up with what it is added to (a parallel path run late beside the lane is a comb,
/// and that is what the first air was). Its latency is declared while either is on.
#[derive(Clone, Debug)]
struct Post {
    /// Its oversampler.
    oversampler: Oversampler,
    /// The post filter.
    resonant: Resonant,
    /// The air's upper mids.
    body: Svf,
    /// The air's top octave.
    top: Svf,
    /// Each air band's fast and slow envelopes.
    envelopes: [(f64, f64); 2],
    /// The exciter's curve, anti-aliased.
    stages: [KernelStage; 2],
}

impl Default for Post {
    fn default() -> Self {
        Self {
            oversampler: Oversampler::new(POST_FACTOR, TICK),
            resonant: Resonant::default(),
            body: Svf::default(),
            top: Svf::default(),
            envelopes: [(0.0, 0.0); 2],
            stages: [KernelStage::new(Kernel::symmetric(Law::Algebraic)); 2],
        }
    }
}

impl Post {
    /// Empty it.
    fn reset(&mut self) {
        self.oversampler.reset();
        self.resonant = Resonant::default();
        self.body.reset();
        self.top.reset();
        self.envelopes = [(0.0, 0.0); 2];
        for stage in &mut self.stages {
            stage.reset();
        }
    }
}

/// What the post filter is told for a tick: the prewarped cutoff, the damping and the drive.
#[derive(Clone, Copy, Debug)]
struct PostFilter {
    /// `tan(π·fc/fs)` at the post rate.
    g: f64,
    /// The damping; below zero it sings.
    k: f64,
    /// Its input gain.
    drive: f64,
}

/// What the air is told for a tick.
#[derive(Clone, Copy, Debug)]
struct PostAir {
    /// The body's and the top's amounts, `0 ..= 1`.
    amounts: [f64; 2],
    /// The envelopes' fast and slow poles at the post rate.
    poles: (f64, f64),
}

/// ⛔ The convolution stage's data: which impulse each corner plays.
const NO_IMPULSE: u8 = 255;
/// The producer's own file.
const USER_IMPULSE: u8 = 254;

/// ⛔ **The state's leading bytes** — the device's own data, versioned.
const STATE_MAGIC: &[u8; 4] = b"OSAT";
/// The layout's version.
const STATE_VERSION: u8 = 1;
/// The state's length: the magic and version, four LFOs of sixteen steps (a value and a random
/// flag each), and four impulse corners.
const STATE_LEN: usize = 4 + 1 + controls::LFOS * STEPS * 5 + 4;

/// ⛔ **The device's own data as bytes** — the drawn steps and the convolution's corners; what
/// [`StockDevice::load_state`] reads back. The face writes it (TASK-654).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn encode_state(
    steps: &[[Step; STEPS]; controls::LFOS],
    corners: [u8; CORNERS],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(STATE_LEN);
    out.extend_from_slice(STATE_MAGIC);
    out.push(STATE_VERSION);
    for lane in steps {
        for step in lane {
            #[allow(clippy::cast_possible_truncation)]
            let value = step.value as f32;
            out.extend_from_slice(&value.to_le_bytes());
            out.push(u8::from(step.random));
        }
    }
    out.extend_from_slice(&corners);
    out
}

/// The state's bytes read back, or `None` for anything not whole.
fn decode_state(bytes: &[u8]) -> Option<([[Step; STEPS]; controls::LFOS], [u8; CORNERS])> {
    if bytes.len() != STATE_LEN || &bytes[..4] != STATE_MAGIC || bytes[4] != STATE_VERSION {
        return None;
    }
    let mut steps = mod_matrix::default_steps();
    let mut at = 5;
    for lane in &mut steps {
        for step in lane.iter_mut() {
            let value = f32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?);
            if !value.is_finite() {
                return None;
            }
            step.value = f64::from(value).clamp(-1.0, 1.0);
            step.random = *bytes.get(at + 4)? != 0;
            at += 5;
        }
    }
    let corners: [u8; CORNERS] = bytes.get(at..at + CORNERS)?.try_into().ok()?;
    for corner in corners {
        if corner != NO_IMPULSE
            && corner != USER_IMPULSE
            && usize::from(corner) >= crate::convolve::GENERATED.len()
        {
            return None;
        }
    }
    Some((steps, corners))
}

/// ⛔ **A seeded randomise** (the secondary reference's): every band's four corners given styles
/// drawn from `seed`'s own stream — the same seed, the same draw. Answers `(control, value)`
/// pairs for the face to set as one operation (TASK-654).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn random_styles(seed: u64) -> [(usize, f64); MAX_BANDS * CORNERS] {
    let mut stream = crate::rng::stream(seed, "saturator/randomise");
    let mut out = [(0, 0.0); MAX_BANDS * CORNERS];
    for band_index in 0..MAX_BANDS {
        for (corner, field) in [B_STYLE, B_STYLE_B, B_STYLE_C, B_STYLE_D]
            .into_iter()
            .enumerate()
        {
            // ⚠ Never the Harmonics style: a randomise is a reach for colours, and the basis
            // with its four dials is a deliberate choice.
            #[allow(clippy::cast_precision_loss)]
            let drawn = stream.below((STYLES.len() - 1) as u64);
            #[allow(clippy::cast_precision_loss)]
            let value = (HARMONICS + 1) as f64 + drawn as f64;
            out[band_index * CORNERS + corner] = (band(band_index, field), value);
        }
    }
    out
}

/// `Wavelyne Saturator` — saturation in bands, styles of its own, moved by anything.
pub(crate) struct Saturator {
    /// Its controls.
    params: Params,
    /// ⛔ The controls as the audio plays them: the matrix's work on top of [`Self::params`].
    effective: Vec<f64>,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// Samples run since the last reset — the tick grid's clock.
    clock: u64,
    /// The band split.
    splitter: Splitter,
    /// Each band's input, per channel, this tick.
    split: [[[f64; TICK]; MAX_BANDS]; CHANNELS],
    /// Each band on each channel: `band * CHANNELS + channel`.
    lanes: Vec<Lane>,
    /// The sources and the matrix.
    modulation: Modulation,
    /// The delay-matched dry, per channel.
    dry: Vec<DryPath>,
    /// The working signal, per channel.
    work: [[f64; TICK]; CHANNELS],
    /// The dry of the tick, per channel.
    dry_tick: [[f64; TICK]; CHANNELS],
    /// The convolution stage's four corners.
    convolvers: [Option<Convolver>; CORNERS],
    /// Which impulse each corner plays.
    impulses: [u8; CORNERS],
    /// The producer's own impulse file.
    user_file: Option<Arc<SampleData>>,
    /// The convolution's scratch: one corner's lanes, and the blend.
    convolved: [[[f64; TICK]; CHANNELS]; 2],
    /// The post stage — the filter and the air — per channel.
    post: [Post; CHANNELS],
    /// ⛔ The levels heard so far this tick: the modulation reads the last whole tick's. In the
    /// order its selectors name them: the input, the side chain, then each band's input.
    heard: [f64; LEVELS],
    /// The level match (Auto Gain) — the one `level::LevelMatch`, the Drive's too.
    matched: level::LevelMatch,
    /// The limiter's gain.
    limit: f64,
    /// Output, smoothed.
    output: Smoothed,
    /// The side chain's peak this tick.
    side: f64,
    /// The input's and the output's peaks this tick, for the face.
    peaks: (f64, f64),
}

impl Saturator {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let params = Params::new(spec);
        let effective = spec.defaults();
        Self {
            params,
            effective,
            sample_rate: 48_000.0,
            clock: 0,
            splitter: Splitter::default(),
            split: [[[0.0; TICK]; MAX_BANDS]; CHANNELS],
            lanes: Vec::new(),
            modulation: Modulation::new(controls::MATRIX_DOMAINS),
            dry: Vec::new(),
            work: [[0.0; TICK]; CHANNELS],
            dry_tick: [[0.0; TICK]; CHANNELS],
            convolvers: [None, None, None, None],
            impulses: [NO_IMPULSE; CORNERS],
            user_file: None,
            convolved: [[[0.0; TICK]; CHANNELS]; 2],
            post: [Post::default(), Post::default()],
            heard: [0.0; LEVELS],
            matched: level::LevelMatch::default(),
            limit: 1.0,
            output: Smoothed::glide(1.0),
            side: 0.0,
            peaks: (0.0, 0.0),
        }
    }

    /// The control at `index` as the audio plays it.
    fn value(&self, index: usize) -> f64 {
        self.effective.get(index).copied().unwrap_or(0.0)
    }

    /// The control at `index` as a whole number.
    fn index_of(&self, index: usize) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = self.value(index).round().max(0.0) as usize;
        whole
    }

    /// How many bands.
    fn bands(&self) -> usize {
        self.index_of(BANDS).clamp(1, MAX_BANDS)
    }

    /// Which oversampling factor.
    fn choice(&self) -> usize {
        self.index_of(OVERSAMPLE).min(FACTORS.len() - 1)
    }

    /// The oversampler's round trip, whole samples.
    fn oversampler_latency(&self) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self
            .lanes
            .first()
            .map_or(0.0, |lane| lane.corners[0].latency(self.choice()))
            .round()
            .max(0.0) as usize;
        latency
    }

    /// The post stage's round trip, whole samples, while it is on.
    fn post_latency(&self, on: bool) -> usize {
        if !on {
            return 0;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self
            .post
            .first()
            .map_or(0.0, |post| post.oversampler.latency_samples())
            .round()
            .max(0.0) as usize;
        latency
    }

    /// ⛔ The convolvers for the corners' impulses. Off the audio thread.
    fn build_convolvers(&mut self) {
        let rate = self.sample_rate;
        let user = self
            .user_file
            .as_ref()
            .and_then(|file| Impulse::from_sample(file, rate));
        for (slot, impulse) in self.convolvers.iter_mut().zip(self.impulses) {
            *slot = match impulse {
                NO_IMPULSE => None,
                USER_IMPULSE => user.as_ref().map(Convolver::new),
                index => Some(Convolver::new(&crate::convolve::generated(
                    usize::from(index),
                    rate,
                ))),
            };
        }
    }

    /// ⛔ **The Harmonics style's settings** this tick.
    fn harmonics(&self) -> HarmonicsSettings {
        let weights = [
            self.value(SECOND) / 100.0,
            self.value(THIRD) / 100.0,
            self.value(FIFTH) / 100.0,
            self.value(SEVENTH) / 100.0,
        ];
        HarmonicsSettings {
            basis: SaturatorBasis::new(weights, self.value(BIAS) / 100.0 * 0.4),
            dynamics: self.value(DYNAMICS) / 100.0,
            tone: Band::high_shelf(self.value(TONE), FLAT_Q, 6.0).coefficients(self.sample_rate),
        }
    }

    /// ⛔ **Every band's settings** this tick, solo and mute resolved.
    fn band_sets(&self, count: usize, latency: usize) -> [BandSet; MAX_BANDS] {
        let mut sets = [BandSet::default(); MAX_BANDS];
        let soloed = (0..count).any(|b| self.index_of(band(b, B_SOLO)) >= 1);
        let rate = self.sample_rate;
        for (index, set) in sets.iter_mut().enumerate().take(count) {
            let at = |field| band(index, field);
            let solo = self.index_of(at(B_SOLO)) >= 1;
            set.sounds = self.index_of(at(B_MUTE)) == 0 && (!soloed || solo);
            set.on = self.index_of(at(B_ON)) >= 1;
            set.styles = [B_STYLE, B_STYLE_B, B_STYLE_C, B_STYLE_D]
                .map(|field| self.index_of(at(field)).min(STYLES.len() - 1));
            let x = self.value(at(B_BLEND_X)) / 100.0;
            let y = self.value(at(B_BLEND_Y)) / 100.0;
            set.weights = [(1.0 - x) * (1.0 - y), x * (1.0 - y), (1.0 - x) * y, x * y];
            let drive_db = self.value(DRIVE) + self.value(at(B_DRIVE));
            let balance = self.value(at(B_DRIVE_BALANCE)) / 100.0;
            set.drive_db = if balance == 0.0 {
                [drive_db, drive_db]
            } else {
                [drive_db - 12.0 * balance, drive_db + 12.0 * balance]
            };
            set.character_db = (self.value(at(B_CHARACTER)) - 50.0) / 50.0 * 12.0;
            set.mix = self.value(at(B_MIX)) / 100.0;
            let level_db = self.value(at(B_LEVEL));
            let gain = if level_db <= -60.0 {
                0.0
            } else if level_db == 0.0 {
                1.0
            } else {
                level::from_db(level_db)
            };
            let (left, right) = level::balance_gains(self.value(at(B_BALANCE)) / 100.0);
            set.gains = [gain * left, gain * right];
            set.feedback = self.value(at(B_FEEDBACK)) / 100.0;
            let ring_hz = self.value(at(B_FEEDBACK_FREQ)).clamp(20.0, 0.45 * rate);
            // ⛔ The loop's whole delay — the tick it waits, the oversampler's round trip and
            // this — is a whole number of the ringing frequency's periods, so it rings THERE.
            #[allow(clippy::cast_precision_loss)]
            let floor = (TICK + 3 + latency) as f64;
            let period = rate / ring_hz;
            let periods = (floor / period).ceil().max(1.0);
            #[allow(clippy::cast_precision_loss)]
            let total = periods * period;
            #[allow(clippy::cast_precision_loss)]
            let past = total - latency as f64;
            set.loop_delay = past;
            set.resonator = Band {
                shape: Shape::BandPass,
                freq_hz: ring_hz,
                q: 4.0,
                gain_db: 0.0,
            }
            .coefficients(rate)
            .normalised_band_pass(4.0);
            set.dynamics = self.value(at(B_DYNAMICS)) / 100.0;
            let tilt = self.value(at(B_TILT));
            set.tilted = tilt != 0.0;
            if set.tilted {
                let pivot = self.value(at(B_TILT_FREQ));
                set.tilt = [
                    Band::low_shelf(pivot, FLAT_Q, -0.5 * tilt).coefficients(rate),
                    Band::high_shelf(pivot, FLAT_Q, 0.5 * tilt).coefficients(rate),
                ];
            }
            let tone = [
                self.value(at(B_BASS)),
                self.value(at(B_MID)),
                self.value(at(B_TREBLE)),
                self.value(at(B_PRESENCE)),
            ];
            set.toned = tone.iter().any(|db| *db != 0.0);
            if set.toned {
                set.tone = [
                    Band::low_shelf(120.0, FLAT_Q, tone[0]).coefficients(rate),
                    Band::bell(800.0, FLAT_Q, tone[1]).coefficients(rate),
                    Band::high_shelf(6_000.0, FLAT_Q, tone[2]).coefficients(rate),
                    Band::bell(3_500.0, 1.0, tone[3]).coefficients(rate),
                ];
            }
        }
        sets
    }

    /// ⛔⛔ **One tick**: `n` frames of `left` and `right`, in place. The audio thread.
    fn tick(&mut self, lanes: [&mut [f64]; CHANNELS], key: Option<[&[f64]; CHANNELS]>) {
        let n = lanes[0].len().min(lanes[1].len()).min(TICK);
        let count = self.bands();
        let choice = self.choice();
        let linear = self.index_of(CROSSOVER_MODE) == 1;
        let latency_os = self.oversampler_latency();
        let filter_on = self.index_of(FILTER_ON) == 1;
        let air_on = self.index_of(AIR_ON) == 1;
        let latency = self.splitter.latency(count, linear)
            + latency_os
            + self.post_latency(filter_on || air_on);
        // ── The input: the dry captured, the gain and the pan ────────────────────────────────
        let input_db = self.value(INPUT);
        let pan = self.value(PAN) / 100.0;
        let (pan_left, pan_right) = level::balance_gains(pan);
        let input_gain = if input_db == 0.0 {
            1.0
        } else {
            level::from_db(input_db)
        };
        let mut input_peak = 0.0_f64;
        for (channel, lane) in lanes.iter().enumerate() {
            let dry = &mut self.dry[channel];
            dry.set_delay(latency);
            let side_gain = input_gain * if channel == 0 { pan_left } else { pan_right };
            for index in 0..n {
                let x = lane[index];
                self.dry_tick[channel][index] = dry.tick(x);
                input_peak = input_peak.max(x.abs());
                self.work[channel][index] = if side_gain == 1.0 { x } else { x * side_gain };
            }
        }
        self.side = key.map_or(0.0, |key| {
            key.iter()
                .flat_map(|lane| lane.iter().take(n))
                .fold(0.0_f64, |peak, x| peak.max(x.abs()))
        });
        let convolution_first = self.index_of(ORDER) == 1;
        if convolution_first {
            self.convolve(n);
        }
        let mid_side = self.index_of(CHANNEL_MODE) == 1;
        if mid_side {
            encode(&mut self.work, n);
        }
        // ── The split ────────────────────────────────────────────────────────────────────────
        let corners = Splitter::corners(
            core::array::from_fn(|k| self.value(CROSSOVER_1 + k)),
            count,
            self.sample_rate,
        );
        self.splitter
            .design(corners, self.index_of(SLOPE).min(3), count, linear);
        for channel in 0..CHANNELS {
            self.splitter.split(
                channel,
                &self.work[channel][..n],
                &mut self.split[channel],
                count,
                linear,
            );
        }
        // ── The bands ────────────────────────────────────────────────────────────────────────
        let sets = self.band_sets(count, latency_os);
        let harmonics = self.harmonics();
        let endless = self.index_of(ENDLESS) == 1;
        let mut band_levels = [0.0_f64; MAX_BANDS];
        for channel in 0..CHANNELS {
            self.work[channel][..n].fill(0.0);
        }
        let single = count == 1;
        for (index, set) in sets.iter().enumerate().take(count) {
            for channel in 0..CHANNELS {
                let lane = &mut self.lanes[index * CHANNELS + channel];
                let input = &self.split[channel][index];
                band_levels[index] = input[..n]
                    .iter()
                    .fold(band_levels[index], |peak, x| peak.max(x.abs()));
                let out = &mut self.work[channel];
                run_lane(
                    lane,
                    &input[..n],
                    &mut out[..n],
                    set,
                    channel,
                    choice,
                    latency_os,
                    harmonics,
                    endless,
                    single,
                );
            }
        }
        // ⛔ Gathered over the whole tick, however the host cut it; read when the next one starts.
        self.heard[HEARD_INPUT] = self.heard[HEARD_INPUT].max(input_peak);
        self.heard[HEARD_SIDE] = self.heard[HEARD_SIDE].max(self.side);
        for (heard, level) in self.heard[HEARD_BANDS..].iter_mut().zip(band_levels) {
            *heard = heard.max(level);
        }
        if mid_side {
            decode(&mut self.work, n);
        }
        if !convolution_first {
            self.convolve(n);
        }
        // ── The post stage — the filter and the air, oversampled together — and the level match ─
        if filter_on || air_on {
            #[allow(clippy::cast_precision_loss)]
            let high = self.sample_rate * POST_FACTOR as f64;
            let filter = filter_on.then(|| {
                let cutoff = self
                    .value(FILTER_CUTOFF)
                    .clamp(20.0, 0.45 * self.sample_rate);
                PostFilter {
                    g: (core::f64::consts::PI * cutoff / high).tan(),
                    k: 2.04f64.mul_add(-self.value(FILTER_RESONANCE) / 100.0, 2.0),
                    drive: level::from_db(self.value(FILTER_DRIVE)),
                }
            });
            let air = air_on.then(|| {
                let body = self.value(AIR_BODY) / 100.0;
                let top = if self.index_of(AIR_LINK) == 1 {
                    body
                } else {
                    self.value(AIR_TOP) / 100.0
                };
                PostAir {
                    amounts: [body, top],
                    poles: (
                        crate::filter::time_coefficient(0.001, high),
                        crate::filter::time_coefficient(0.040, high),
                    ),
                }
            });
            for channel in 0..CHANNELS {
                run_post(
                    &mut self.post[channel],
                    &mut self.work[channel][..n],
                    filter,
                    air,
                );
            }
        }
        if self.index_of(AUTO_GAIN) == 1 {
            for index in 0..n {
                let dry = 0.5 * (self.dry_tick[0][index].powi(2) + self.dry_tick[1][index].powi(2));
                let wet = 0.5 * (self.work[0][index].powi(2) + self.work[1][index].powi(2));
                let gain = self.matched.gain(dry, wet);
                self.work[0][index] *= gain;
                self.work[1][index] *= gain;
            }
        }
        // ── Output, limiter, mix ─────────────────────────────────────────────────────────────
        self.output.set(level::from_db(self.value(OUTPUT)));
        let from = self.output;
        let mix = self.value(MIX) / 100.0;
        let limiting = self.index_of(LIMITER) == 1;
        for channel in 0..CHANNELS {
            let mut output = from;
            for index in 0..n {
                self.work[channel][index] *= output.advance();
            }
            self.output = output;
        }
        if limiting {
            let ceiling = level::from_db(-0.3);
            let release = crate::filter::time_coefficient(0.1, self.sample_rate);
            for index in 0..n {
                let peak = self.work[0][index].abs().max(self.work[1][index].abs());
                let wanted = if peak > ceiling { ceiling / peak } else { 1.0 };
                self.limit = if wanted < self.limit {
                    wanted
                } else {
                    release * (self.limit - wanted) + wanted
                };
                for channel in 0..CHANNELS {
                    self.work[channel][index] =
                        (self.work[channel][index] * self.limit).clamp(-ceiling, ceiling);
                }
            }
        }
        let mut output_peak = self.peaks.1;
        for (channel, lane) in lanes.into_iter().enumerate() {
            for ((out, shaped), dry) in lane[..n]
                .iter_mut()
                .zip(&self.work[channel][..n])
                .zip(&self.dry_tick[channel][..n])
            {
                *out = mix * (shaped - dry) + *dry;
                output_peak = output_peak.max(out.abs());
            }
        }
        self.peaks = (self.peaks.0.max(input_peak), output_peak);
    }

    /// ⛔ **The convolution stage** on [`Self::work`]: up to four impulses blended across X and
    /// Y, its width, against the signal by its mix. The audio thread: nothing allocated.
    fn convolve(&mut self, n: usize) {
        if self.index_of(CONVOLUTION) != 1 || self.convolvers.iter().all(Option::is_none) {
            return;
        }
        let x = self.value(CONVOLUTION_X) / 100.0;
        let y = self.value(CONVOLUTION_Y) / 100.0;
        let weights = [(1.0 - x) * (1.0 - y), x * (1.0 - y), (1.0 - x) * y, x * y];
        let width = self.value(CONVOLUTION_WIDTH) / 100.0;
        let mix = self.value(CONVOLUTION_MIX) / 100.0;
        let [corner, blend] = &mut self.convolved;
        for lane in blend.iter_mut() {
            lane[..n].fill(0.0);
        }
        for (convolver, weight) in self.convolvers.iter_mut().zip(weights) {
            let Some(convolver) = convolver else {
                continue;
            };
            // ⚠ A corner out of the blend still hears the signal, so it is ready when the pad
            // moves to it: its tail is the signal's, not a stale one.
            corner[0][..n].copy_from_slice(&self.work[0][..n]);
            corner[1][..n].copy_from_slice(&self.work[1][..n]);
            let [left, right] = corner;
            convolver.process(&mut left[..n], &mut right[..n]);
            if weight > 0.0 {
                for channel in 0..CHANNELS {
                    for index in 0..n {
                        blend[channel][index] += weight * corner[channel][index];
                    }
                }
            }
        }
        let [blend_left, blend_right] = blend;
        let [left, right] = &mut self.work;
        for ((left, right), (l, r)) in left[..n]
            .iter_mut()
            .zip(right[..n].iter_mut())
            .zip(blend_left[..n].iter().zip(&blend_right[..n]))
        {
            let mid = 0.5 * (l + r);
            let side = 0.5 * (l - r) * width;
            *left = mix * (mid + side - *left) + *left;
            *right = mix * (mid - side - *right) + *right;
        }
    }
}

/// Left and right into mid and side, in place.
fn encode(work: &mut [[f64; TICK]; CHANNELS], n: usize) {
    let [left, right] = work;
    for (l, r) in left[..n].iter_mut().zip(right[..n].iter_mut()) {
        let (a, b) = (*l, *r);
        *l = 0.5 * (a + b);
        *r = 0.5 * (a - b);
    }
}

/// Mid and side back to left and right, in place.
fn decode(work: &mut [[f64; TICK]; CHANNELS], n: usize) {
    let [mid, side] = work;
    for (m, s) in mid[..n].iter_mut().zip(side[..n].iter_mut()) {
        let (a, b) = (*m, *s);
        *m = a + b;
        *s = a - b;
    }
}

/// ⛔⛔ **One band on one channel for a tick**, its output ADDED into `out`.
#[allow(clippy::too_many_arguments)]
fn run_lane(
    lane: &mut Lane,
    input: &[f64],
    out: &mut [f64],
    set: &BandSet,
    channel: usize,
    choice: usize,
    latency: usize,
    harmonics: HarmonicsSettings,
    endless: bool,
    single: bool,
) {
    let n = input.len();
    lane.dry.set_delay(latency);
    // ⛔ The band's dry, delayed to its output — what its mix blends against, and all it is when
    // it is off. Captured before anything is done to the input.
    let mut dry = [0.0; TICK];
    for (slot, x) in dry[..n].iter_mut().zip(input) {
        *slot = lane.dry.tick(*x);
    }
    if !set.sounds {
        lane.peak = 0.0;
        return;
    }
    if !set.on {
        for (o, d) in out.iter_mut().zip(&dry[..n]) {
            *o += *d * set.gains[channel];
        }
        return;
    }
    let mut signal = [0.0; TICK];
    signal[..n].copy_from_slice(input);
    // ── The loop: what came out, a whole number of periods ago, rung ─────────────────────────
    if set.feedback > 0.0 {
        if let Some(ring) = lane.ring.as_ref() {
            lane.resonator.set_coefficients(set.resonator);
            let gate_pole: f64 = 0.999;
            for (index, sample) in signal[..n].iter_mut().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let back = set.loop_delay - index as f64 - 1.0;
                let heard = bound_feedback(ring.read(back));
                let rung = lane.resonator.process(heard);
                // ⛔ Unless the loop may ring for ever, it is held by the input: when the input
                // stops, the loop's gain fades with it.
                let level = sample.abs();
                lane.gate = (gate_pole * (lane.gate - level) + level).max(level);
                let gate = if endless {
                    1.0
                } else {
                    (lane.gate * 30.0).min(1.0)
                };
                *sample += 1.2 * set.feedback * gate * rung;
            }
        }
    }
    // ── The dynamics knob ────────────────────────────────────────────────────────────────────
    if set.dynamics != 0.0 {
        if let Some(detector) = lane.detector.as_mut() {
            // ⚠ The ratio is the tick's, solved once — the same number every sample (TASK-655).
            let ratio = 9.0f64.mul_add(set.dynamics, 1.0);
            for sample in &mut signal[..n] {
                let level_db = level::to_db(detector.process(*sample));
                let gain_db = if set.dynamics > 0.0 {
                    // ⛔ The one gain computer and its knee.
                    let threshold = -10.0 - 30.0 * set.dynamics;
                    crate::devices::dynamics::gain_reduction_db(level_db, threshold, ratio, 6.0)
                } else {
                    // Expansion below the threshold: the same knee, the level mirrored.
                    let threshold = -40.0;
                    let below = -crate::devices::dynamics::gain_reduction_db(
                        2.0 * threshold - level_db,
                        threshold,
                        1_000.0,
                        6.0,
                    );
                    (-3.0 * set.dynamics.abs() * below).max(-60.0)
                };
                *sample *= level::from_db(gain_db);
            }
        }
    }
    // ── The tilt, the corners, the tone ──────────────────────────────────────────────────────
    if set.tilted {
        for (filter, design) in lane.tilt.iter_mut().zip(set.tilt) {
            filter.set_coefficients(design);
            for sample in &mut signal[..n] {
                *sample = filter.process(*sample);
            }
        }
    }
    let drive_db = set.drive_db[channel];
    let corner_set = CornerSettings {
        drive: level::from_db(drive_db),
        drive_db,
        character_db: set.character_db,
        choice,
        harmonics,
    };
    let mut blended = [0.0; TICK];
    // ⚠ The first corner alone, at a weight of exactly one, is copied rather than weighted, so
    // the device at its defaults is the old one to the bit.
    let only_first = set.weights[0] >= 1.0 - 1e-12;
    let (corners, outs) = (&mut lane.corners, &mut lane.out);
    for corner in 0..CORNERS {
        let weight = set.weights[corner];
        let live = weight > 1e-6;
        if live && !lane.live[corner] {
            corners[corner].reset();
        }
        lane.live[corner] = live;
        if !live {
            continue;
        }
        let target = &mut outs[corner];
        corners[corner].run(
            set.styles[corner],
            &signal[..n],
            &mut target[..n],
            &corner_set,
        );
        if only_first {
            blended[..n].copy_from_slice(&target[..n]);
        } else {
            for (b, o) in blended[..n].iter_mut().zip(&target[..n]) {
                *b += weight * o;
            }
        }
    }
    if set.toned {
        for (filter, design) in lane.tone.iter_mut().zip(set.tone) {
            filter.set_coefficients(design);
            for sample in &mut blended[..n] {
                *sample = filter.process(*sample);
            }
        }
    }
    // ── Mix, level, the loop's memory, the sum ───────────────────────────────────────────────
    let gain = set.gains[channel];
    let mut peak = 0.0_f64;
    for index in 0..n {
        let mut y = blended[index];
        if set.mix < 1.0 {
            y = set.mix * (y - dry[index]) + dry[index];
        }
        if let Some(ring) = lane.ring.as_mut() {
            ring.write(y);
        }
        if gain != 1.0 {
            y *= gain;
        }
        peak = peak.max(y.abs());
        // ⚠ One band at unity is the band itself, written rather than summed, so the device at
        // its defaults is the old one to the bit.
        if single {
            out[index] = y;
        } else {
            out[index] += y;
        }
    }
    lane.peak = peak;
}

/// ⛔ **The post stage on one channel's tick**, oversampled: the resonant low-pass, then the air
/// — the upper mids and the top octave each excited by a gentle anti-aliased curve and added
/// back, riding the band's own level and eased off on its transients (brilliance that follows
/// the signal, not a fixed lift). The audio thread: nothing allocated.
fn run_post(post: &mut Post, lane: &mut [f64], filter: Option<PostFilter>, air: Option<PostAir>) {
    let Post {
        oversampler,
        resonant,
        body,
        top,
        envelopes,
        stages,
    } = post;
    let _ = oversampler.run(lane, |over| {
        for sample in over.iter_mut() {
            let mut x = *sample;
            if let Some(filter) = filter {
                x = resonant.process(x, filter.g, filter.k, filter.drive);
            }
            if let Some(air) = air {
                let bands = [body.process(x), top.process(x)];
                let mut lift = 0.0;
                for (which, band) in bands.into_iter().enumerate() {
                    let (quick, steady) = &mut envelopes[which];
                    let level = band.abs();
                    *quick = crate::filter::flush_denormal(air.poles.0 * (*quick - level) + level);
                    *steady =
                        crate::filter::flush_denormal(air.poles.1 * (*steady - level) + level);
                    // ⚠ Where a transient jumps over the steady level, the excitation backs off.
                    let ease = ((*steady + 1e-9) / (*quick + 1e-9)).min(1.0);
                    lift += stages[which].process(3.0 * band * air.amounts[which] * ease) / 3.0;
                }
                x += 1.4 * lift;
            }
            *sample = x;
        }
    });
}

impl StockDevice for Saturator {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        let rate = crate::devices::usable_rate(sample_rate);
        self.sample_rate = rate;
        self.splitter.prepare(rate);
        let longest_ring = (rate / 20.0).ceil() + 512.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ring = longest_ring as usize;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let oversampled = Oversampler::kernel_latency_at(16).ceil() as usize * 2 + 4;
        self.lanes = (0..MAX_BANDS * CHANNELS)
            .map(|_| {
                let mut lane = Lane::default();
                for corner in &mut lane.corners {
                    corner.prepare(rate);
                }
                lane.dry.prepare(oversampled);
                lane.ring = Some(DelayLine::new(ring));
                lane.detector = Some(Follower::new(Detection::Peak, 0.003, 0.120, rate));
                lane
            })
            .collect();
        self.modulation.prepare(rate, controls::COUNT);
        self.dry = (0..CHANNELS)
            .map(|_| {
                let mut path = DryPath::default();
                // ⚠ Room for the split, the bands' oversampler and the post stage's.
                path.prepare(self.splitter.latency(MAX_BANDS, true) + 2 * oversampled + 8);
                path
            })
            .collect();
        #[allow(clippy::cast_precision_loss)]
        let high = rate * POST_FACTOR as f64;
        for post in &mut self.post {
            *post = Post::default();
            post.body = Svf::new(Band::band_pass(3_500.0, 0.8), high);
            post.top = Svf::new(Band::high_pass(10_000.0, FLAT_Q), high);
        }
        self.build_convolvers();
        self.output.prepare(rate);
        self.matched = level::LevelMatch::new(0.3, rate, (-24.0, 24.0));
        self.reset();
        self.settle();
    }

    fn settle(&mut self) {
        for (index, value) in self.effective.iter_mut().enumerate() {
            *value = self.params.get(index);
        }
        self.output.jump(level::from_db(self.params.get(OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        if let Some(slot) = self.effective.get_mut(index) {
            *slot = self.params.get(index);
        }
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        let linear = self.params.index_at(CROSSOVER_MODE) == 1;
        let bands = self.params.index_at(BANDS).clamp(1, MAX_BANDS);
        let post_on = self.params.index_at(FILTER_ON) == 1 || self.params.index_at(AIR_ON) == 1;
        let total = self.splitter.latency(bands, linear)
            + self.oversampler_latency()
            + self.post_latency(post_on);
        u32::try_from(total).unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        self.splitter.reset();
        for lane in &mut self.lanes {
            for corner in &mut lane.corners {
                corner.reset();
            }
            lane.live = [false; CORNERS];
            lane.dry.reset();
            if let Some(ring) = lane.ring.as_mut() {
                ring.reset();
            }
            lane.resonator.reset();
            lane.gate = 0.0;
            if let Some(detector) = lane.detector.as_mut() {
                detector.reset();
            }
            for filter in lane.tilt.iter_mut().chain(lane.tone.iter_mut()) {
                filter.reset();
            }
            lane.peak = 0.0;
        }
        for path in &mut self.dry {
            path.reset();
        }
        for convolver in self.convolvers.iter_mut().flatten() {
            convolver.reset();
        }
        for post in &mut self.post {
            post.reset();
        }
        self.heard = [0.0; LEVELS];
        self.modulation.reset();
        self.matched.reset();
        self.limit = 1.0;
        self.clock = 0;
        self.side = 0.0;
        self.peaks = (0.0, 0.0);
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.run(block, None);
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.run(block, Some(key));
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        #[allow(clippy::cast_possible_truncation)]
        let db = |amplitude: f64| level::to_db(amplitude).max(-120.0) as f32;
        out[0] = db(self.peaks.0);
        out[1] = db(self.peaks.1);
        for band_index in 0..MAX_BANDS.min(READINGS - 2) {
            let peak = (0..CHANNELS)
                .filter_map(|channel| self.lanes.get(band_index * CHANNELS + channel))
                .fold(0.0_f64, |peak, lane| peak.max(lane.peak));
            out[2 + band_index] = db(peak);
        }
        true
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        let Some((steps, corners)) = decode_state(state) else {
            return false;
        };
        self.modulation.steps = steps;
        self.impulses = corners;
        self.build_convolvers();
        true
    }

    fn load_sample(&mut self, slot: usize, sample: Option<Arc<SampleData>>) {
        if slot == 0 {
            self.user_file = sample;
            self.build_convolvers();
        }
    }
}

impl Saturator {
    /// ⛔ **The host's block, a tick at a time on the absolute grid** — so the same signal is
    /// the same output however the host splits it.
    fn run(&mut self, block: &mut Block<'_>, key: Option<[&[f64]; CHANNELS]>) {
        if self.lanes.len() < MAX_BANDS * CHANNELS || self.dry.len() < CHANNELS {
            return;
        }
        let frames = block.frames();
        let context = block.context;
        let notes = block.notes;
        let mut note = 0;
        let specs = self.params.spec().params;
        self.peaks = (0.0, 0.0);
        let modulating = Modulation::active(&self.params, &controls::MATRIX);
        let [left, right] = &mut block.lanes;
        let mut at = 0;
        while at < frames {
            #[allow(clippy::cast_possible_truncation)]
            let into = (self.clock % TICK as u64) as usize;
            let take = (TICK - into).min(frames - at);
            // ⛔ The notes before this piece are heard first; those inside it are heard before the
            // next piece. So a note always moves the tick AFTER the one it lands in, whatever
            // frame the host's block began on.
            #[allow(clippy::cast_possible_truncation)]
            let start = at as u32;
            while let Some(timed) = notes.get(note) {
                if timed.frame >= start {
                    break;
                }
                self.modulation.hear(timed.message);
                note += 1;
            }
            // ⛔⛔ **Every source moves once a tick, at the tick's start, by a whole tick** — on
            // the absolute grid, never by the piece the host's block happened to leave — and it
            // reads the levels the whole last tick heard.
            if into == 0 {
                self.modulation.levels = core::mem::take(&mut self.heard);
                if modulating {
                    self.modulation
                        .advance(&self.params, &controls::MATRIX, &context, at, TICK);
                    self.modulation.apply(
                        &self.params,
                        &controls::MATRIX,
                        specs,
                        &mut self.effective,
                    );
                }
            }
            let key_part = key.map(|[key_left, key_right]| {
                [
                    key_left
                        .get(at..(at + take).min(key_left.len()))
                        .unwrap_or(&[]),
                    key_right
                        .get(at..(at + take).min(key_right.len()))
                        .unwrap_or(&[]),
                ]
            });
            self.tick(
                [&mut left[at..at + take], &mut right[at..at + take]],
                key_part,
            );
            self.clock += take as u64;
            at += take;
        }
        while let Some(timed) = notes.get(note) {
            self.modulation.hear(timed.message);
            note += 1;
        }
        if !modulating {
            // ⚠ The controls as they are, once the matrix lets go of them.
            for (index, value) in self.effective.iter_mut().enumerate() {
                *value = self.params.get(index);
            }
        }
    }
}
