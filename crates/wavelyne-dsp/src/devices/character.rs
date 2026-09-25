//! `Feint`, `Wear`, `Gild` and `Skywave` — the four signature devices whose
//! advantage is a **seed** or a model rather than the arrangement.
//!
//! ## ⛔ Why a seed is an advantage and not a detail
//!
//! ▶ Randomised effects everywhere else are unrepeatable: a stutter that sounded
//! right on the third pass is gone by the fourth, and a producer's only recourse
//! is to bounce it before it changes. Here the randomness is a **function of the
//! project's seed**, so the same session renders the same record — and a
//! *re-roll* is a seed change, which is one undoable operation rather than a
//! gamble.
//!
//! ⛔ So no device in this module reads a clock, and none keeps a generator
//! running between renders. `reset` puts every stream back where it started.

use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{DryPath, Params, Smoothed, Wobble};
use crate::filter::{Band, DcBlocker, OnePole, Svf};
use crate::level;
use crate::oversample::Oversampler;
use crate::rng;

/// The flat Q every simple filter here uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

// ─────────────────────────────────────────────────────────────────────────────
// Gild
// ─────────────────────────────────────────────────────────────────────────────

/// `Gild`'s control indices, in panel order.
mod gild {
    /// How hard it is driven.
    pub(super) const DRIVE: usize = 0;
    /// How much second harmonic.
    pub(super) const SECOND: usize = 1;
    /// Third.
    pub(super) const THIRD: usize = 2;
    /// Fifth.
    pub(super) const FIFTH: usize = 3;
    /// Seventh.
    pub(super) const SEVENTH: usize = 4;
    /// How far off centre.
    pub(super) const BIAS: usize = 5;
    /// Where the pre-emphasis sits.
    pub(super) const TONE: usize = 6;
    /// How much the input's level moves the drive.
    pub(super) const DYNAMICS: usize = 7;
    /// Output.
    pub(super) const OUTPUT: usize = 8;
    /// Dry/wet.
    pub(super) const MIX: usize = 9;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// How many times `Gild` oversamples. ⚠ § 2 asks for 8×.
const GILD_OVERSAMPLE: usize = 8;

/// ⛔ **How fast the normalising level follows the signal.**
///
/// ⚠ Slow, and deliberately: it has to be steady enough that the harmonic mix
/// does not move with every cycle, and quick enough to follow a performance.
/// Per sample rather than per block, so a fade does not step.
const GILD_LEVEL_DECAY: f64 = 0.9995;

/// ⛔ **The Chebyshev polynomials of the first kind, to the ninth order.**
///
/// ▶ **This is the whole device, and it is why it is not a waveshaper.**
/// `Tₙ(cos θ) = cos(nθ)` — feed a Chebyshev polynomial a sine and the *n*th one
/// answers the *n*th harmonic and nothing else. So a weighted sum of them
/// produces exactly the harmonic mix the weights ask for, which is what lets a
/// producer dial the second and the fifth independently.
///
/// ⚠ A curve — a `tanh`, a clipper, a fold — gives whatever mix falls out of its
/// shape, and the only control anybody has over it is "more". That is the
/// difference § 2's realism note names.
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

/// `Gild` — saturation where the harmonics are chosen.
pub(crate) struct Gild {
    /// Its controls.
    params: Params,
    /// One oversampler per channel. ⛔ Never shared — see `drive.rs`.
    oversamplers: Vec<Oversampler>,
    /// The pre-emphasis, per channel.
    tone: [Svf; CHANNELS],
    /// The DC an asymmetric mix leaves.
    blockers: [DcBlocker; CHANNELS],
    /// The level the Dynamics control follows.
    envelope: [OnePole; CHANNELS],
    /// ⛔ **What the input is normalised BY**, per channel — see `process`.
    level: [f64; CHANNELS],
    /// ⛔ **That level, delayed by as long as the oversampler takes to hand a
    /// sample to the kernel** — so the scale a sample is divided by is the one
    /// its own arrival set. Per channel.
    level_delay: Vec<DryPath>,
    /// The delayed level, one per frame of the block, per channel — what the
    /// kernel reads. ⚠ Sized in `prepare`.
    levels: Vec<Vec<f64>>,
    /// Scratch for the oversampled pass, per channel.
    scratch: Vec<Vec<f64>>,
    /// ⛔ **Where the delay-matched dry sits while the wet is shaped.**
    ///
    /// ⚠ **A second buffer, allocated in `prepare`, and not a `to_vec` in
    /// `process`.** The first version copied the lane with `to_vec` every block
    /// — an allocation on the audio thread, which Build Philosophy § 3 forbids
    /// outright and which no test would have caught, because it works.
    dry_scratch: Vec<Vec<f64>>,
    /// The delay-matched dry, per channel.
    dry: Vec<crate::devices::DryPath>,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Gild {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            oversamplers: Vec::new(),
            tone: [Svf::default(); CHANNELS],
            blockers: [DcBlocker::default(); CHANNELS],
            envelope: [OnePole::default(); CHANNELS],
            level: [0.0; CHANNELS],
            level_delay: Vec::new(),
            levels: Vec::new(),
            scratch: Vec::new(),
            dry_scratch: Vec::new(),
            dry: Vec::new(),
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }
}

/// The orders `Gild`'s four controls weight, in panel order.
const GILD_ORDERS: [usize; 4] = [2, 3, 5, 7];

/// ⛔ **The weighted basis, set up once a block.**
///
/// ⚠ Everything here but the input depends on the four weights and the Bias
/// alone, so it is solved when the block starts — the resting value and the
/// normaliser used to be re-solved for every OVERSAMPLED sample, eight times a
/// base sample, for numbers that cannot change inside a block.
#[derive(Clone, Copy, Debug)]
struct GildBasis {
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

impl GildBasis {
    /// The basis `weights` and `bias` describe.
    fn new(weights: [f64; 4], bias: f64) -> Self {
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
            for (index, order) in GILD_ORDERS.into_iter().enumerate() {
                if weights[index].abs() > 1e-9 {
                    resting += weights[index] * chebyshev(order, bias);
                }
            }
            resting
        };
        let total: f64 = 1.0 + weights.iter().map(|w| w.abs()).sum::<f64>();
        let top = GILD_ORDERS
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
    /// ⚠ **One run of the recurrence for all four orders.** [`chebyshev`] runs
    /// it from the start for each, so `T₇` redid the steps `T₅` had just taken;
    /// every `Tₙ` here is the value that function answers, step for step, so
    /// the sum is the same to the bit.
    fn shape(&self, x: f64) -> f64 {
        let driven = (x + self.bias).clamp(-1.5, 1.5);
        let mut sum = driven;
        let mut previous = 1.0;
        let mut current = driven;
        let mut slot = 0;
        for order in 2..=self.top {
            let next = 2.0 * driven * current - previous;
            previous = current;
            current = next;
            if order == GILD_ORDERS[slot] {
                if self.weights[slot].abs() > 1e-9 {
                    sum += self.weights[slot] * current;
                }
                slot += 1;
            }
        }
        (sum - self.rest) / self.total
    }
}

impl StockDevice for Gild {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.oversamplers = (0..CHANNELS)
            .map(|_| Oversampler::new(GILD_OVERSAMPLE, max_block.max(1)))
            .collect();
        self.scratch = (0..CHANNELS).map(|_| vec![0.0; max_block.max(1)]).collect();
        self.dry_scratch = (0..CHANNELS).map(|_| vec![0.0; max_block.max(1)]).collect();
        self.levels = (0..CHANNELS).map(|_| vec![0.0; max_block.max(1)]).collect();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let kernel_late = Oversampler::kernel_latency_at(GILD_OVERSAMPLE).round() as usize;
        self.level_delay = (0..CHANNELS)
            .map(|_| DryPath::delayed(kernel_late))
            .collect();
        self.dry = (0..CHANNELS)
            .map(|_| {
                let mut path = crate::devices::DryPath::default();
                path.prepare(512);
                path
            })
            .collect();
        for channel in 0..CHANNELS {
            self.blockers[channel] = DcBlocker::new(10.0, sample_rate);
            self.envelope[channel] = OnePole::from_time(0.03, sample_rate);
        }
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(gild::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = self
            .oversamplers
            .first()
            .map_or(0.0, Oversampler::latency_samples)
            .round()
            .max(0.0) as u32;
        samples
    }

    fn reset(&mut self) {
        for oversampler in &mut self.oversamplers {
            oversampler.reset();
        }
        for filter in &mut self.tone {
            filter.reset();
        }
        for blocker in &mut self.blockers {
            blocker.reset();
        }
        for envelope in &mut self.envelope {
            envelope.reset();
        }
        for path in &mut self.dry {
            path.reset();
        }
        for path in &mut self.level_delay {
            path.reset();
        }
        self.level = [0.0; CHANNELS];
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.oversamplers.len() < CHANNELS {
            return;
        }
        let drive = level::from_db(self.params.get(gild::DRIVE));
        let weights = [
            self.params.get(gild::SECOND) / 100.0,
            self.params.get(gild::THIRD) / 100.0,
            self.params.get(gild::FIFTH) / 100.0,
            self.params.get(gild::SEVENTH) / 100.0,
        ];
        let bias = self.params.get(gild::BIAS) / 100.0 * 0.4;
        let basis = GildBasis::new(weights, bias);
        let dynamics = self.params.get(gild::DYNAMICS) / 100.0;
        let mix = self.params.get(gild::MIX) / 100.0;
        self.output
            .set(level::from_db(self.params.get(gild::OUTPUT)));
        // ⛔ Per SAMPLE (CRD16), the same glide for both channels: each runs a
        // copy from where the block starts.
        let output_from = self.output;
        let latency = self.latency_samples() as usize;

        for channel in 0..CHANNELS {
            self.tone[channel].set(
                Band::high_shelf(self.params.get(gild::TONE), FLAT_Q, 6.0),
                self.sample_rate,
            );
        }

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
            let mut output = output_from;
            let taken = frames.min(self.scratch[channel].len());
            // ⛔ **The delayed dry, captured BEFORE the wet pass overwrites the
            // lane** — the rule `DryPath` exists for, and the single most common
            // bug in a parallel path.
            self.dry[channel].set_delay(latency);
            for index in 0..taken {
                self.dry_scratch[channel][index] = self.dry[channel].tick(lane[index]);
            }

            // ⛔⛔ **THE INPUT IS NORMALISED BEFORE THE BASIS, AND THAT IS WHAT
            // MAKES THE CONTROLS INDEPENDENT.**
            //
            // ▶ `Tₙ(cos θ) = cos nθ` holds **at unit amplitude**. Feed a
            // Chebyshev polynomial a quiet sine and it answers a mixture of
            // lower harmonics as well as its own — so turning the fifth up
            // moved the third by a factor of five, which is exactly the
            // "whatever falls out of the curve" behaviour this device exists to
            // replace. Dividing by the running envelope before the basis and
            // multiplying back after is § 2's *level-tracking pre-emphasis*,
            // and it is not a refinement: without it the device does not do the
            // thing it is for.
            for index in 0..taken {
                let sensed = self.envelope[channel].process(lane[index].abs());
                let moved = drive * (1.0 + dynamics * sensed * 2.0);
                let pre = self.tone[channel].process(lane[index]) * moved;
                self.level[channel] = self.level[channel].max(pre.abs()) * GILD_LEVEL_DECAY
                    + pre.abs() * (1.0 - GILD_LEVEL_DECAY);
                self.scratch[channel][index] = pre;
                // ⚠ Floored AFTER the delay too: the line starts empty, and a
                // scale of zero is a divide by zero.
                self.levels[channel][index] = self.level_delay[channel]
                    .tick(self.level[channel])
                    .max(1e-4);
            }

            // ⛔⛔ **CRD11 — THE SCALE FOLLOWS PER SAMPLE, NOT PER BLOCK.** It
            // used to be one scale for the whole block, taken from the level at
            // the block's END — and the scale multiplies the harmonics back up,
            // so a scale that jumped at a boundary was a step in the output
            // there: a click every 480 frames on a bass note, whose envelope
            // ripples within a cycle, and a different set of clicks at every
            // host period. ⚠ The level is the slow follower above, so this is
            // not the audio-rate ring modulation a per-sample |x| would be.
            let levels = &self.levels[channel][..taken];
            let result =
                self.oversamplers[channel].run(&mut self.scratch[channel][..taken], |run| {
                    for (group, scale) in run.chunks_mut(GILD_OVERSAMPLE).zip(levels) {
                        for sample in group {
                            *sample = basis.shape(*sample / scale) * scale;
                        }
                    }
                });
            if result.is_err() {
                for (sample, scale) in self.scratch[channel][..taken].iter_mut().zip(levels) {
                    *sample = basis.shape(*sample / scale) * scale;
                }
            }

            for index in 0..taken {
                let shaped =
                    self.blockers[channel].process(self.scratch[channel][index]) * output.advance();
                let dry = self.dry_scratch[channel][index];
                lane[index] = mix.mul_add(shaped - dry, dry);
            }
            self.output = output;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wear
// ─────────────────────────────────────────────────────────────────────────────

/// `Wear`'s control indices, in panel order.
mod wear {
    /// Which medium.
    pub(super) const MEDIUM: usize = 0;
    /// How old.
    pub(super) const AGE: usize = 1;
    /// How often it drops out.
    pub(super) const DROPOUTS: usize = 2;
    /// The slow wobble.
    pub(super) const WOW: usize = 3;
    /// The fast one.
    pub(super) const FLUTTER: usize = 4;
    /// Where the groove wear takes the top off.
    pub(super) const WEAR_KHZ: usize = 5;
    /// How many bits the converter has.
    pub(super) const BITS: usize = 6;
    /// Whether it is dithered.
    pub(super) const DITHER: usize = 7;
    /// How loud the crackle is.
    pub(super) const CRACKLE: usize = 8;
    /// Dry/wet.
    pub(super) const MIX: usize = 9;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// `Wear` — tape, vinyl and converter aging, repeatably.
pub(crate) struct Wear {
    /// Its controls.
    params: Params,
    /// The wobble's delay line, per channel.
    lines: Vec<DelayLine>,
    /// ⛔ **The transport's wobble — ONE, for both channels.** A dropout is the
    /// tape lifting off both, and a wobble is the tape moving under both.
    /// ⚠ There used to be one per channel, started, reset and advanced
    /// together with the same arguments — the same numbers twice.
    wobble: Wobble,
    /// The groove wear, per channel.
    groove: [Svf; CHANNELS],
    /// ⛔ **The defect map's stream.** Seeded, never from a clock.
    defects: rng::Stream,
    /// The crackle's stream.
    crackle: rng::Stream,
    /// The dither's.
    dither: rng::Stream,
    /// How many samples the current dropout has left.
    dropout: f64,
    /// How deep it is.
    dropout_depth: f64,
    /// ⛔ **How much has gone through lately**, which every noise here rides on.
    ///
    /// ▶ A real machine hisses, crackles and dithers whether or not anything is
    /// playing. A plugin that does is one a producer removes the first time they
    /// solo a quiet passage — and `silence_in_silence_out`, the gate that
    /// catches a device making noise out of nothing, fails on it. Same decision
    /// as `Spool`'s hiss and the bucket line's clock whine, in the same words.
    activity: f64,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Wear {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            lines: Vec::new(),
            wobble: Wobble::default(),
            groove: [Svf::default(); CHANNELS],
            defects: rng::stream(0, "fx/wear/defect"),
            crackle: rng::stream(0, "fx/wear/crackle"),
            dither: rng::stream(0, "fx/wear/dither"),
            dropout: 0.0,
            dropout_depth: 1.0,
            activity: 0.0,
            mix: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }
}

/// ⛔⛔ **What each Medium IS — the transport, the surface and the gaps.**
///
/// ▶ The selector used to be read and dropped (`let _ = depth;`): Tape, Vinyl
/// and Converter rendered the same bytes. Each is now the machine its name
/// says:
///
/// - **Tape** — the transport as the controls set it, the head's wear, the tape
///   lifting off the head for a dropout. ⚠ Unchanged, so a session saved on the
///   default renders what it did.
/// - **Vinyl** — an off-centre record turning at 33⅓: the wow at the platter's
///   own 0.556 Hz rather than a capstan's, very little flutter (a platter has
///   mass a capstan does not), and the surface's crackle doubled.
/// - **Converter** — no transport at all, so no wow, no flutter and no surface;
///   what ages is the conversion, and a dropout is a digital mute rather than a
///   tape lifting.
#[derive(Clone, Copy, Debug)]
struct WearMedium {
    /// How much of the Wow control reaches the transport.
    wow: f64,
    /// And of the Flutter control.
    flutter: f64,
    /// How fast the transport turns against a tape machine's capstan.
    rate_scale: f64,
    /// How much of the Crackle control is heard.
    crackle: f64,
    /// Whether a dropout silences outright.
    mutes: bool,
}

impl WearMedium {
    /// The medium the selector's `index` names.
    const fn of(index: usize) -> Self {
        match index {
            // ⚠ 33⅓ rpm is 0.556 Hz, against the tape's 0.61 Hz wow.
            1 => Self {
                wow: 1.0,
                flutter: 0.25,
                rate_scale: 0.556 / 0.61,
                crackle: 2.0,
                mutes: false,
            },
            2 => Self {
                wow: 0.0,
                flutter: 0.0,
                rate_scale: 1.0,
                crackle: 0.0,
                mutes: true,
            },
            _ => Self {
                wow: 1.0,
                flutter: 1.0,
                rate_scale: 1.0,
                crackle: 1.0,
                mutes: false,
            },
        }
    }
}

impl StockDevice for Wear {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (0.02 * sample_rate) as usize + 64;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.mix.prepare(sample_rate);
        self.settle();
        self.reset();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(wear::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ The wobble's read position is real delay — the same rule `Oxide`
        // states — and it is declared.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (WEAR_WOBBLE_S * self.sample_rate + 4.0).round().max(0.0) as u32;
        samples
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        self.wobble.reset();
        for filter in &mut self.groove {
            filter.reset();
        }
        // ⛔ **Back to the start, so the same seed renders the same record.**
        self.defects = rng::stream(0, "fx/wear/defect");
        self.crackle = rng::stream(0, "fx/wear/crackle");
        self.dither = rng::stream(0, "fx/wear/dither");
        self.dropout = 0.0;
        self.dropout_depth = 1.0;
        self.activity = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.lines.len() < CHANNELS {
            return;
        }
        let medium = WearMedium::of(self.params.index_at(wear::MEDIUM));
        let age = self.params.get(wear::AGE) / 20.0;
        let per_minute = self.params.get(wear::DROPOUTS);
        let wow = self.params.get(wear::WOW) / 100.0 * medium.wow;
        let flutter = self.params.get(wear::FLUTTER) / 100.0 * medium.flutter;
        let wear_hz = self.params.get(wear::WEAR_KHZ) * 1_000.0;
        let bits = self.params.get(wear::BITS);
        let dithering = self.params.on(wear::DITHER);
        let crackle_db = self.params.get(wear::CRACKLE);
        let crackle = if crackle_db <= -90.0 {
            0.0
        } else {
            level::from_db(crackle_db) * medium.crackle
        };
        self.mix.set(self.params.get(wear::MIX) / 100.0);

        // ⛔ **A Poisson process, one draw per sample.** § 2 asks for a seeded
        // defect map at a rate per second; the probability that a defect starts
        // in any one sample is the rate over the sample rate, which is exactly
        // what a Poisson process is and costs one comparison.
        let chance = (per_minute / 60.0) / self.sample_rate;

        for channel in 0..CHANNELS {
            self.groove[channel].set(
                Band::low_pass(
                    (wear_hz * (1.0 - age * 0.6)).clamp(1_000.0, self.sample_rate * 0.45),
                    FLAT_Q,
                ),
                self.sample_rate,
            );
        }

        let wobble_depth = WEAR_WOBBLE_S * self.sample_rate;
        let centre = wobble_depth + 4.0;
        let steps = 2.0_f64.powf(bits.clamp(2.0, 24.0)) * 0.5;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ **One defect map for both channels.** A dropout is the tape
            // lifting off the head, and it lifts off both.
            if self.dropout > 0.0 {
                self.dropout -= 1.0;
            } else if chance > 0.0 && self.defects.unit() < chance {
                // ⚠ 3 to 40 ms, which is § 2's range.
                let length = self.defects.range(3.0, 40.0) / 1_000.0 * self.sample_rate;
                self.dropout = length;
                let depth = self.defects.range(0.05, 0.6);
                // ⚠ A converter does not lift off a head: a dropout is a mute.
                self.dropout_depth = if medium.mutes { 0.0 } else { depth };
            } else {
                self.dropout_depth = 1.0;
            }
            let gap = if self.dropout > 0.0 {
                self.dropout_depth
            } else {
                1.0
            };

            // ⛔ Everything that adds noise rides on this — see
            // `Wear::activity`.
            let loudest = left[index].abs().max(right[index].abs());
            self.activity = if loudest > self.activity {
                loudest
            } else {
                (self.activity - loudest).mul_add(0.9999, loudest)
            };
            let alive = self.activity > 1e-6;
            // ⚠ Once a frame, for both channels — see `Wear::wobble` — and at
            // the medium's own speed.
            let wander =
                self.wobble
                    .advance_scaled(wow, flutter, self.sample_rate, medium.rate_scale);
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();

            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let dry = lane[index];
                self.lines[channel].write(dry);
                let mut signal =
                    self.lines[channel].read(wander.mul_add(wobble_depth, centre).max(1.0));
                signal = self.groove[channel].process(signal) * gap;

                // ⛔ **Requantisation, with the dither BEFORE the round.**
                // Dither added afterwards is noise; added before, it is what
                // turns quantisation distortion into noise — which is the whole
                // reason it exists.
                if bits < 24.0 {
                    let offset = if dithering && alive {
                        (self.dither.unit() + self.dither.unit() - 1.0) / steps
                    } else {
                        0.0
                    };
                    signal = ((signal + offset) * steps).round() / steps;
                }
                if alive && crackle > 0.0 && self.crackle.unit() < 0.0005 * (1.0 + age * 4.0) {
                    signal += self.crackle.bipolar() * crackle * self.activity.min(1.0);
                }
                lane[index] = mix.mul_add(signal - dry, dry);
            }
        }
    }
}

/// ⛔ **How far `Wear`'s wobble can pull the signal**, in seconds.
///
/// ⚠ It is also latency, for the same reason `Oxide`'s is: the read head has to
/// sit back far enough to wander either way. Declared.
const WEAR_WOBBLE_S: f64 = 0.001;

// ─────────────────────────────────────────────────────────────────────────────
// Feint
// ─────────────────────────────────────────────────────────────────────────────

/// `Feint`'s control indices, in panel order.
mod feint {
    /// How often it fires.
    pub(super) const DENSITY: usize = 0;
    /// How long a slice is.
    pub(super) const SLICE: usize = 1;
    /// How many play backwards.
    pub(super) const REVERSE: usize = 2;
    /// How far they may jump in pitch.
    pub(super) const PITCH: usize = 3;
    /// How much of a slice is heard.
    pub(super) const GATE: usize = 4;
    /// How many times one repeats.
    pub(super) const REPEAT: usize = 5;
    /// A filter on the stutter.
    pub(super) const FILTER: usize = 6;
    /// Dry/wet.
    pub(super) const MIX: usize = 7;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// How many bars `Feint`'s ring holds. ⚠ § 2 asks for four.
const FEINT_BARS: f64 = 4.0;

/// The slice lengths it offers, in beats.
///
/// ⛔⛔ **THE LAST TWO WERE WRONG BY A FACTOR OF TWO** until 2026-09-17.
///
/// ▶ `registry.rs` labels these `["1/4", "1/8", "1/16", "1/32", "1/8T",
/// "1/16T"]` — byte for byte the same list `Tread` uses — and this table said
/// `1/6` and `1/12` where `TREAD_GRIDS` says `1/3` and `1/6`. An eighth triplet
/// is three to a quarter, so a third of a beat; Feint stuttered at a SIXTEENTH
/// triplet and called it an eighth.
///
/// ⚠ Silent: the panel agreed with itself, the sound agreed with nothing, and
/// a producer setting Feint and Tread to the same labelled division got two
/// different rhythms. `the_division_labels_name_the_beats_the_dsp_uses` in
/// `note.rs` held the right answer all along and could not see this table.
const FEINT_SLICES: [f64; 6] = [1.0, 0.5, 0.25, 0.125, 1.0 / 3.0, 1.0 / 6.0];

/// `Feint` — the stutter that re-rolls identically.
pub(crate) struct Feint {
    /// Its controls.
    params: Params,
    /// The ring the slices come from.
    lines: Vec<DelayLine>,
    /// The stutter's own filter, per channel.
    filter: [Svf; CHANNELS],
    /// ⛔ The seeded stream.
    dice: rng::Stream,
    /// How far into the current slice it is.
    into_slice: f64,
    /// How long the slice is, in samples.
    slice_length: f64,
    /// Whether the current slice is firing.
    firing: bool,
    /// How far back it reads.
    offset: f64,
    /// At what rate.
    rate: f64,
    /// How far into the read it is.
    read: f64,
    /// How much of the slice is heard.
    gate: f64,
    /// Which slice the lane is on, so the draw is indexed rather than streamed.
    step: u64,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Feint {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            lines: Vec::new(),
            filter: [Svf::default(); CHANNELS],
            dice: rng::stream(0, "fx/feint"),
            into_slice: 0.0,
            slice_length: 1.0,
            firing: false,
            offset: 0.0,
            rate: 1.0,
            read: 0.0,
            gate: 1.0,
            step: 0,
            mix: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Feint {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        // ⚠ Four bars at the slowest tempo the transport offers.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (FEINT_BARS * 4.0 * 60.0 / 20.0 * sample_rate) as usize + 8;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.mix.prepare(sample_rate);
        self.settle();
        self.reset();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(feint::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        for filter in &mut self.filter {
            filter.reset();
        }
        // ⛔ **Back to the start.** § 2: *"a render is reproducible and a
        // re-roll is a seed change written as one undoable Operation."*
        self.dice = rng::stream(0, "fx/feint");
        // ⛔ **Every field a fresh device starts with**, not only the counters.
        // `slice_length` used to survive: after a stop the first slice waited
        // out the old slice's length instead of rolling at once, so a render
        // after a stop was the pattern shifted by a slice — not the record a
        // fresh one makes.
        self.into_slice = 0.0;
        self.slice_length = 1.0;
        self.firing = false;
        self.offset = 0.0;
        self.rate = 1.0;
        self.read = 0.0;
        self.gate = 1.0;
        self.step = 0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.lines.len() < CHANNELS {
            return;
        }
        // ⛔ **Seeded from the project.** Two sessions with the same seed
        // stutter identically, on any machine.
        let per_beat = self.sample_rate * 60.0 / block.context.tempo_bpm.max(1.0);
        let beats = FEINT_SLICES
            .get(self.params.index_at(feint::SLICE))
            .copied()
            .unwrap_or(0.25);
        let length = (beats * per_beat).max(16.0);
        let density = self.params.get(feint::DENSITY) / 100.0;
        let reverse = self.params.get(feint::REVERSE) / 100.0;
        let jump = self.params.get(feint::PITCH);
        let gate = self.params.get(feint::GATE) / 100.0;
        let repeats = self.params.index_at(feint::REPEAT) + 1;
        self.mix.set(self.params.get(feint::MIX) / 100.0);

        for channel in 0..CHANNELS {
            self.filter[channel].set(
                Band::low_pass(self.params.get(feint::FILTER), FLAT_Q),
                self.sample_rate,
            );
        }

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            self.into_slice += 1.0;
            if self.into_slice >= self.slice_length {
                self.into_slice = 0.0;
                self.slice_length = length;
                self.step += 1;
                // ⛔ **Indexed by the step, not streamed.** A generator drawn
                // from once per slice would give a different pattern the moment
                // the block size changed; re-seeding from the step means the
                // hundredth slice is the hundredth slice however it was
                // reached.
                let mut draw = rng::stream(self.step, "fx/feint/slice");
                self.firing = draw.unit() < density;
                self.gate = gate;
                let backwards = draw.unit() < reverse;
                let semitones = if jump > 0.0 {
                    draw.range(-jump, jump).round()
                } else {
                    0.0
                };
                self.rate = (semitones / 12.0).exp2() * if backwards { -1.0 } else { 1.0 };
                #[allow(clippy::cast_precision_loss)]
                let which = draw.below(repeats as u64) as f64;
                self.offset = length * (which + 1.0);
                self.read = 0.0;
            }

            let heard = self.into_slice < self.slice_length * self.gate;
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let dry = lane[index];
                self.lines[channel].write(dry);
                if !self.firing {
                    lane[index] = dry;
                    continue;
                }
                if !heard {
                    // ⛔ **A stutter's gate SILENCES.** Passing the dry through
                    // instead is "no effect", which is what the first version
                    // did — the output was the input in every window and the
                    // Gate control could not be heard at all.
                    lane[index] = mix.mul_add(-dry, dry);
                    continue;
                }
                // ⚠ A backwards slice walks toward the head; a transposed one
                // walks at its own rate. Same arithmetic as a grain.
                let position = (self.offset - self.read * (self.rate - 1.0))
                    .clamp(2.0, self.lines[channel].max_delay());
                let slice = self.lines[channel].read(position);
                let filtered = self.filter[channel].process(slice);
                lane[index] = mix.mul_add(filtered - dry, dry);
            }
            if self.firing && heard {
                self.read += 1.0;
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Skywave
// ─────────────────────────────────────────────────────────────────────────────

/// `Skywave`'s control indices, in panel order.
mod skywave {
    /// How wide the channel is.
    pub(super) const BANDWIDTH: usize = 0;
    /// How fast it fades.
    pub(super) const FADE_RATE: usize = 1;
    /// How deep.
    pub(super) const FADE_DEPTH: usize = 2;
    /// How far apart the two paths are.
    pub(super) const PATH_DELAY: usize = 3;
    /// How hard the compander works.
    pub(super) const COMPANDER: usize = 4;
    /// Where the heterodyne whistle sits.
    pub(super) const CARRIER: usize = 5;
    /// How loud the static is.
    pub(super) const STATIC: usize = 6;
    /// Below what it mutes.
    pub(super) const SQUELCH: usize = 7;
    /// Dry/wet.
    pub(super) const MIX: usize = 8;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// ⛔ **The bottom of a shortwave channel**, in hertz. ⚠ § 2's number.
const SKYWAVE_LOW_HZ: f64 = 300.0;

/// `Skywave` — the shortwave link, modelled.
pub(crate) struct Skywave {
    /// Its controls.
    params: Params,
    /// The channel's band, per channel.
    band: [[Svf; 2]; CHANNELS],
    /// The second propagation path.
    lines: Vec<DelayLine>,
    /// The fade's own phase.
    fade: f64,
    /// The compander's envelope.
    envelope: [OnePole; CHANNELS],
    /// The carrier whistle's phase.
    carrier: f64,
    /// ⛔ The static's seeded stream.
    dice: rng::Stream,
    /// Where the squelch currently is.
    squelch: f64,
    /// ⛔ How much has gone through lately — the same rule `Wear` states, and
    /// `silence_in_silence_out` is what makes it a rule rather than a taste.
    activity: f64,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Skywave {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            band: [[Svf::default(); 2]; CHANNELS],
            lines: Vec::new(),
            fade: 0.0,
            envelope: [OnePole::default(); CHANNELS],
            carrier: 0.0,
            dice: rng::stream(0, "fx/skywave"),
            squelch: 1.0,
            activity: 0.0,
            mix: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Skywave {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (0.05 * sample_rate) as usize + 64;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        for channel in 0..CHANNELS {
            // ⚠ 3 ms attack — § 2's compander.
            self.envelope[channel] = OnePole::from_time(0.003, sample_rate);
        }
        self.mix.prepare(sample_rate);
        self.settle();
        self.reset();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(skywave::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        for channel in &mut self.band {
            for filter in channel {
                filter.reset();
            }
        }
        for line in &mut self.lines {
            line.reset();
        }
        for envelope in &mut self.envelope {
            envelope.reset();
        }
        self.fade = 0.0;
        self.carrier = 0.0;
        self.squelch = 1.0;
        self.activity = 0.0;
        self.dice = rng::stream(0, "fx/skywave");
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.lines.len() < CHANNELS {
            return;
        }
        let bandwidth = self.params.get(skywave::BANDWIDTH);
        let fade_rate = self.params.get(skywave::FADE_RATE);
        let fade_depth = self.params.get(skywave::FADE_DEPTH);
        let path_ms = self.params.get(skywave::PATH_DELAY);
        let compander = self.params.get(skywave::COMPANDER) / 100.0;
        let carrier_hz = self.params.get(skywave::CARRIER);
        let static_db = self.params.get(skywave::STATIC);
        let noise = if static_db <= -90.0 {
            0.0
        } else {
            level::from_db(static_db)
        };
        let squelch_db = self.params.get(skywave::SQUELCH);
        self.mix.set(self.params.get(skywave::MIX) / 100.0);

        for channel in 0..CHANNELS {
            self.band[channel][0].set(Band::high_pass(SKYWAVE_LOW_HZ, FLAT_Q), self.sample_rate);
            self.band[channel][1].set(
                Band::low_pass(bandwidth.max(SKYWAVE_LOW_HZ * 1.5), FLAT_Q),
                self.sample_rate,
            );
        }

        let fade_step = fade_rate / self.sample_rate;
        let carrier_step = carrier_hz / self.sample_rate;
        let path = path_ms / 1_000.0 * self.sample_rate;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            self.fade = (self.fade + fade_step).fract();
            self.carrier = (self.carrier + carrier_step).fract();
            // ⛔ **Selective fading is two paths that come and go against each
            // other**, not a tremolo. The second path is delayed, so where they
            // cancel depends on frequency — which is why a fading shortwave
            // signal goes hollow rather than just quiet.
            let sweep = (core::f64::consts::TAU * self.fade).sin();
            let second = level::from_db(fade_depth * 0.5 * (1.0 - sweep));
            let loudest = left[index].abs().max(right[index].abs());
            self.activity = if loudest > self.activity {
                loudest
            } else {
                (self.activity - loudest).mul_add(0.9999, loudest)
            };
            // ⛔ A band that hissed on a silent track is one nobody keeps.
            let alive = self.activity > 1e-6;

            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let dry = lane[index];
                let cut = self.band[channel][0].process(dry);
                let mut signal = self.band[channel][1].process(cut);

                self.lines[channel].write(signal);
                let delayed = self.lines[channel].read(path.max(1.0));
                signal = signal.mul_add(1.0, delayed * second);

                // ⛔ **A 2:1 syllabic compander**, which is what a shortwave
                // link uses to fit speech into its dynamic range — and what
                // makes the noise floor breathe between words.
                if compander > 0.0 {
                    let sensed = self.envelope[channel].process(signal.abs()).max(1e-5);
                    let gain = sensed.powf(-0.5 * compander);
                    signal *= gain.clamp(0.25, 8.0);
                }

                if alive && noise > 0.0 {
                    signal += self.dice.bipolar() * noise;
                    // ⚠ Impulsive, not white: a shortwave band is mostly quiet
                    // with sharp crashes in it.
                    if self.dice.unit() < 0.0002 {
                        signal += self.dice.bipolar() * noise * 40.0;
                    }
                }
                if alive && carrier_hz > 0.0 {
                    signal += (core::f64::consts::TAU * self.carrier).sin() * noise * 6.0;
                }

                let level_db = level::to_db(signal.abs().max(1e-9));
                let wanted = if level_db < squelch_db { 0.0 } else { 1.0 };
                self.squelch += (wanted - self.squelch) * 0.001;
                lane[index] = mix.mul_add(signal * self.squelch - dry, dry);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{measure_latency, render, silence_in_silence_out, sine, GATE_RATE};

    /// One of the four, prepared at the gate rate.
    fn device(type_id: &str) -> Box<dyn StockDevice> {
        registry::build(type_id, GATE_RATE, 512).expect("built")
    }

    /// The energy in a narrow band, phase-blind.
    fn band_energy(signal: &[f64], freq_hz: f64) -> f64 {
        let mut filter = Svf::new(Band::band_pass(freq_hz, 12.0), GATE_RATE);
        let mut total = 0.0;
        for sample in signal {
            let banded = filter.process(*sample);
            total += banded * banded;
        }
        #[allow(clippy::cast_precision_loss)]
        let length = signal.len().max(1) as f64;
        (total / length).sqrt()
    }

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        for (type_id, count, first) in [
            ("gild", gild::COUNT, "drive"),
            ("wear", wear::COUNT, "medium"),
            ("feint", feint::COUNT, "density"),
            ("skywave", skywave::COUNT, "bandwidth"),
        ] {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), count, "{type_id}");
            assert_eq!(spec.params[0].id, first, "{type_id}");
        }
    }

    #[test]
    fn gilds_normaliser_does_not_step_where_the_host_splits_the_blocks() {
        // ⛔ **CRD11 — one normalising scale a block, taken from the block's
        // END.** The scale multiplies the harmonics back up, so a scale that
        // jumps at a block boundary is a step in the output at the boundary —
        // a click every 480 frames on a bass note, whose envelope ripples
        // within a cycle — and a different set of steps at every host period.
        let input = sine(80.0, 0.6, 24_000, GATE_RATE);
        let run = |block: usize| -> Vec<f64> {
            let mut gild = device("gild");
            gild.set_param(gild::THIRD, 60.0);
            gild.set_param(gild::FIFTH, 40.0);
            render(gild.as_mut(), &input, block)
        };
        let reference = run(1);
        // ⚠ A NaN anywhere is a failure, not a zero: `f64::max` drops a NaN,
        // and a Gild that answered NaN on every sample passed this once.
        assert!(reference.iter().all(|s| s.is_finite()), "Gild answered NaN");
        for block in [480_usize, 441] {
            let rendered = run(block);
            assert!(rendered.iter().all(|s| s.is_finite()), "Gild answered NaN");
            let worst = rendered
                .iter()
                .zip(&reference)
                .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
            assert!(
                worst < 1e-9,
                "Gild in {block}-frame blocks differed from one frame at a time by {worst:.5}"
            );
        }
    }

    #[test]
    fn the_medium_selector_is_a_different_machine() {
        // ⛔ **`let _ = depth;` — the Medium selector was read and dropped.**
        // Tape, Vinyl and Converter rendered the same bytes. Each medium now
        // wobbles at its own rate and depth and wears its own way, so the
        // selector is a machine rather than a label.
        let input = sine(3_000.0, 0.4, 48_000, GATE_RATE);
        let run = |medium: f64| -> Vec<f64> {
            let mut wear = device("wear");
            wear.set_param(wear::MEDIUM, medium);
            wear.set_param(wear::DROPOUTS, 0.0);
            wear.set_param(wear::CRACKLE, -90.0);
            render(wear.as_mut(), &input, 480)
        };
        let media: Vec<Vec<f64>> = (0..3).map(|medium| run(f64::from(medium))).collect();
        for first in 0..3 {
            for second in first + 1..3 {
                let apart = media[first]
                    .iter()
                    .zip(&media[second])
                    .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
                assert!(
                    apart > 0.01,
                    "media {first} and {second} rendered the same thing (max difference {apart:e})"
                );
            }
        }
    }

    #[test]
    fn a_chebyshev_polynomial_answers_exactly_its_own_harmonic() {
        // ⛔⛔ **THE PROPERTY THE WHOLE DEVICE RESTS ON.** `Tₙ(cos θ) = cos nθ`:
        // feed the third one a sine and it answers the third harmonic and
        // nothing else. A waveshaper gives whatever mix falls out of its curve;
        // this is what lets a producer dial the fifth without touching the
        // third.
        let frames = 1 << 15;
        let input = sine(500.0, 1.0, frames, GATE_RATE);
        for order in [2_usize, 3, 5, 7] {
            let shaped: Vec<f64> = input.iter().map(|x| chebyshev(order, *x)).collect();
            let settled = &shaped[frames / 2..];
            #[allow(clippy::cast_precision_loss)]
            let wanted = band_energy(settled, 500.0 * order as f64);
            let others: f64 = [2_usize, 3, 5, 7]
                .into_iter()
                .filter(|other| *other != order)
                .map(|other| {
                    #[allow(clippy::cast_precision_loss)]
                    let hz = 500.0 * other as f64;
                    band_energy(settled, hz)
                })
                .fold(0.0_f64, f64::max);
            assert!(
                wanted > others * 8.0,
                "the {order}th polynomial put {wanted:.4} in its own harmonic and {others:.4} in another"
            );
        }
    }

    #[test]
    fn the_harmonics_are_dialled_independently() {
        // ⛔ § 2's realism note in one assertion: turning the fifth up moves the
        // fifth and leaves the third where it was.
        let frames = 1 << 15;
        let input = sine(400.0, 0.4, frames, GATE_RATE);
        let harmonics = |fifth: f64| -> (f64, f64) {
            let mut gild = device("gild");
            gild.set_param(gild::DRIVE, 0.0);
            gild.set_param(gild::SECOND, 0.0);
            gild.set_param(gild::THIRD, 40.0);
            gild.set_param(gild::FIFTH, fifth);
            gild.set_param(gild::SEVENTH, 0.0);
            gild.set_param(gild::BIAS, 0.0);
            gild.set_param(gild::DYNAMICS, 0.0);
            gild.set_param(gild::MIX, 100.0);
            let out = render(gild.as_mut(), &input, 128);
            let settled = &out[frames / 2..];
            (band_energy(settled, 1_200.0), band_energy(settled, 2_000.0))
        };
        let (third_off, fifth_off) = harmonics(0.0);
        let (third_on, fifth_on) = harmonics(80.0);
        assert!(
            fifth_on > fifth_off * 4.0,
            "the fifth went from {fifth_off:.5} to {fifth_on:.5}"
        );
        assert!(
            (third_on / third_off.max(1e-12) - 1.0).abs() < 0.6,
            "turning the fifth up moved the third from {third_off:.5} to {third_on:.5}"
        );
    }

    #[test]
    fn a_seeded_device_renders_the_same_thing_twice() {
        // ⛔⛔ **THE ADVANTAGE.** § 2 asks for a render to be reproducible and a
        // re-roll to be a seed change. Two fresh devices on the same input must
        // agree sample for sample.
        let input = sine(300.0, 0.4, 24_000, GATE_RATE);
        for type_id in ["wear", "feint", "skywave"] {
            let mut first = device(type_id);
            let mut second = device(type_id);
            if type_id == "wear" {
                first.set_param(wear::DROPOUTS, 90.0);
                second.set_param(wear::DROPOUTS, 90.0);
                first.set_param(wear::CRACKLE, -30.0);
                second.set_param(wear::CRACKLE, -30.0);
            }
            let a = render(first.as_mut(), &input, 128);
            let b = render(second.as_mut(), &input, 128);
            assert_eq!(a, b, "{type_id} rendered two different takes");
        }
    }

    #[test]
    fn a_stutter_fires_and_leaves_a_gap() {
        // ⚠ At full density with a short gate the output has to be quieter than
        // the input somewhere — a stutter that never gated would be a delay.
        let input = sine(440.0, 0.5, 48_000, GATE_RATE);
        let mut feint = device("feint");
        feint.set_param(feint::DENSITY, 100.0);
        feint.set_param(feint::GATE, 30.0);
        feint.set_param(feint::MIX, 100.0);
        let out = render(feint.as_mut(), &input, 128);
        let window = 512;
        let mut quietest = f64::INFINITY;
        let mut loudest = 0.0_f64;
        let mut at = 24_000;
        while at + window <= out.len() {
            let peak = out[at..at + window]
                .iter()
                .fold(0.0_f64, |worst, s| worst.max(s.abs()));
            quietest = quietest.min(peak);
            loudest = loudest.max(peak);
            at += window;
        }
        assert!(loudest > 0.1, "the stutter played nothing: {loudest}");
        assert!(
            quietest < loudest * 0.2,
            "the gate left {quietest:.4} against a peak of {loudest:.4}"
        );
    }

    #[test]
    fn requantisation_really_quantises() {
        // ⛔ A Bit Depth control that only added noise would be a noise
        // generator with a misleading name. ⚠ Dither off, so the steps are
        // steps: with it on they are deliberately smeared, which is what dither
        // is for.
        let input = sine(200.0, 0.5, 8_192, GATE_RATE);
        let mut wear = device("wear");
        wear.set_param(wear::BITS, 6.0);
        wear.set_param(wear::DITHER, 0.0);
        wear.set_param(wear::WOW, 0.0);
        wear.set_param(wear::FLUTTER, 0.0);
        wear.set_param(wear::DROPOUTS, 0.0);
        wear.set_param(wear::CRACKLE, -90.0);
        wear.set_param(wear::AGE, 0.0);
        wear.set_param(wear::WEAR_KHZ, 20.0);
        let out = render(wear.as_mut(), &input, 128);
        let step = 1.0 / (2.0_f64.powi(6) * 0.5);
        let settled = &out[4_096..];
        let off_grid = settled
            .iter()
            .filter(|sample| {
                let steps = *sample / step;
                (steps - steps.round()).abs() > 1e-6
            })
            .count();
        assert_eq!(off_grid, 0, "{off_grid} samples were not on the 6-bit grid");
    }

    #[test]
    fn none_of_them_makes_a_sound_out_of_silence() {
        for type_id in ["gild", "wear", "feint", "skywave"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    #[test]
    fn each_declares_the_latency_it_has() {
        // ⛔ `Gild` oversamples and `Wear`'s wobble needs somewhere to wander;
        // both are real delay and both are declared. `Feint` and `Skywave` add
        // none.
        for type_id in ["gild", "wear"] {
            let mut device = device(type_id);
            let declared = device.latency_samples() as usize;
            assert!(declared > 0, "{type_id} declared nothing");
            let measured = measure_latency(device.as_mut(), 8_192).expect("an impulse came out");
            assert!(
                measured >= declared && measured - declared <= 8,
                "{type_id} declared {declared} and measured {measured}"
            );
        }
        for type_id in ["feint", "skywave"] {
            assert_eq!(device(type_id).latency_samples(), 0, "{type_id}");
        }
    }
    /// ⛔⛔ **FEINT'S SLICES ARE THE BEATS ITS LABELS NAME.**
    ///
    /// ▶ `FEINT_SLICES`' last two entries were `1/6` and `1/12` against labels
    /// reading `1/8T` and `1/16T` — half the length they claimed, shipped, with
    /// every layer agreeing with itself. `note.rs` has held the correct mapping
    /// in `the_division_labels_name_the_beats_the_dsp_uses` since the arpeggiator
    /// was written; it simply could not see this table.
    ///
    /// ⚠ **Asserted against the labels `registry.rs` actually publishes**, not
    /// against a list retyped here — a second copy of the labels would drift the
    /// same way the beats did.
    #[test]
    fn feints_slices_are_the_beats_its_labels_name() {
        use crate::registry;

        let spec = registry::find("feint").expect("feint is in the roster");
        let slice = spec
            .params
            .iter()
            .find(|param| param.id == "slice")
            .expect("feint has a slice control");

        // ⚠ The beats each label names, from the same table `note.rs` pins.
        let named = |label: &str| -> f64 {
            match label {
                "1/4" => 1.0,
                "1/8" => 0.5,
                "1/16" => 0.25,
                "1/32" => 0.125,
                "1/8T" => 1.0 / 3.0,
                "1/16T" => 1.0 / 6.0,
                other => panic!("no beat is written down for the label {other}"),
            }
        };

        assert_eq!(
            slice.choices.len(),
            FEINT_SLICES.len(),
            "the panel offers {} slices and the DSP has {}",
            slice.choices.len(),
            FEINT_SLICES.len()
        );

        for (at, label) in slice.choices.iter().enumerate() {
            let want = named(label);
            let have = FEINT_SLICES[at];
            assert!(
                (have - want).abs() < 1e-9,
                "the panel says {label} and the DSP stutters at {have} beats, not {want}"
            );
        }
    }
}
