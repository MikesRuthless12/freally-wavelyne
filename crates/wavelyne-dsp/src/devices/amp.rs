//! `Oxide`, `Furnace` and `Baffle` — the tape machine, the amplifier head and
//! the cabinet — and the `Guitar Amp`, Freally Handscore's amp and 4×12 in one
//! (`wavelyne-amp`, TASK-379), which is not either of the last two and is
//! measured against both: see [`GuitarAmp`].
//!
//! ⛔ **They are meant to be used in that order and they are three devices
//! anyway.** A producer wants the cabinet without the head as often as with it,
//! and the head into a real cabinet more often than either; folding them into
//! one device with three sections would be a device that cannot be taken apart.
//!
//! ## ⚠ The honest limit, per § 5 — and it is different for each
//!
//! ⛔ **`Oxide`'s gap loss is the real physics.** A playback head cannot resolve
//! a wavelength shorter than its own gap, and the loss is exactly
//! `|sin(x)/x|` with `x = π·f·g/v` — one formula, no fitting, and the reason the
//! same tape is duller at 7½ ips than at 15. The head bump's *frequency* moving
//! with speed is real for the same reason.
//!
//! ⚠ **`Oxide`'s hysteresis is NOT a Jiles-Atherton solve.** § 2 asks for the
//! magnetisation loop to be integrated; what is built is the anhysteretic
//! Langevin curve with a directional lag — so it has a loop, its width moves
//! with Bias, and it distorts asymmetrically on a rising edge against a falling
//! one, but it is not the differential equation.
//!
//! ⚠ **`Furnace`'s tone stack is NOT the nodal solution.** § 2 asks for the
//! passive stack to be solved as a circuit that loads the stage before it, and
//! for the response to sit within ±0.3 dB of that solution. What is built is
//! three interacting sections with the characteristic mid scoop — so the
//! controls interact and the stack has the shape, but **the ±0.3 dB criterion
//! is not claimed**. What *is* gated is that the curve the panel draws is the
//! curve the audio has, and that the power section compresses by the specified
//! amount past clip.
//!
//! ⚠ **`Furnace` driven hard puts −60 dB of energy off the harmonics, and that
//! is its design's limit, measured** (TASK-379A, `tests/the_amps_measured.rs`).
//! All of its gain is in front of the first triode, so from about 36 dB of Gain
//! a loud note drives that stage 30–45 dB past its knee, and the edges it makes
//! are steeper than 8× and first-order averaging can band-limit: on a 3.1 kHz
//! tone at full scale, the harmonics near the 8× rate fold to −60 dB in the
//! band. Class A reads the same, so it is the triodes and not the crossover.
//! Up to 24 dB of Gain a −12 dBFS tone stays under −100 dB. What would move
//! the hard-driven figure is a higher factor (at its cost) or a Miller pole in
//! front of each stage, as the Guitar Amp has — a different voice, so the
//! owner's ear's to choose, not a fix to slip in.
//!
//! ⚠ **`Baffle` is a lumped model, and "no impulse responses" is the part that
//! is literally true.** There is not a sample of convolution in it: a resonant
//! high-pass for the driver, a bell for the cone break-up, a fourth-order
//! alignment for a ported box, a shelf for the baffle edge and a short tank for
//! the room. Its free-air resonance is where its panel says it is, which is
//! gated; its Thiele-Small parameters are not derived from a real driver.

use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{DryPath, Params, Smoothed, Wobble};
use crate::fdn::Fdn;
use crate::filter::{Band, DcBlocker, OnePole, Svf};
use crate::level;
use crate::oversample::Oversampler;
use crate::rng;
use crate::shaper::{Curve, Shaper};
use wavelyne_amp::{Amp, Voice};

/// The flat Q every simple section in this module uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

// ─────────────────────────────────────────────────────────────────────────────
// Oxide
// ─────────────────────────────────────────────────────────────────────────────

/// `Oxide`'s control indices, in panel order.
mod oxide {
    /// How hard the tape is hit.
    pub(super) const INPUT: usize = 0;
    /// The bias current, which sets how linear the tape is.
    pub(super) const BIAS: usize = 1;
    /// How fast the tape moves.
    pub(super) const SPEED: usize = 2;
    /// Which oxide.
    pub(super) const FORMULATION: usize = 3;
    /// How much of the head bump is kept.
    pub(super) const HEAD_BUMP: usize = 4;
    /// Where the top starts coming off.
    pub(super) const HF_LOSS: usize = 5;
    /// The slow wobble.
    pub(super) const WOW: usize = 6;
    /// The fast one.
    pub(super) const FLUTTER: usize = 7;
    /// The noise floor.
    pub(super) const HISS: usize = 8;
    /// How worn the head is.
    pub(super) const WEAR: usize = 9;
    /// Dry/wet.
    pub(super) const MIX: usize = 10;
    /// Output trim.
    pub(super) const OUTPUT: usize = 11;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = OUTPUT + 1;
}

/// ⛔ **The tape speeds `Oxide` offers**, in inches per second.
const SPEEDS_IPS: [f64; 3] = [7.5, 15.0, 30.0];

/// ⛔ **The playback head's gap**, in inches.
///
/// ⚠ A real professional head is around 100 microinches. It is a constant rather
/// than a control because it is a property of the machine, and the *speed* is
/// what a producer changes — which is the whole reason a slower tape is duller.
const HEAD_GAP_INCHES: f64 = 0.000_1;

/// ⛔ **Where the head bump sits at 15 ips**, in hertz.
///
/// ⚠ § 2's acceptance names 55 Hz at 15 ips, and the bump moves with speed
/// because it comes from the tape wrapping the head — a longer wrap in
/// wavelengths is a lower frequency. See [`Oxide::bump_hz`].
const BUMP_HZ_AT_15: f64 = 55.0;

/// How many times `Oxide` oversamples. ⚠ § 2 asks for 8×.
const OXIDE_OVERSAMPLE: usize = 8;

/// ⛔ **How far the transport's wobble can pull the tape**, in seconds.
///
/// ⚠ A fixed physical displacement, not a fraction of anything: a capstan's
/// eccentricity does not know what is being recorded. ⛔ It is also **latency**,
/// because the read head has to sit that far back to have somewhere to wander
/// to — see `Oxide::latency_samples`, which declares it.
const WOBBLE_SECONDS: f64 = 0.000_8;

/// How much further back the read sits than the wobble can reach, in samples.
const WOBBLE_MARGIN: f64 = 4.0;

/// The oxide formulations, as (saturation knee, hysteresis width) pairs.
///
/// ⚠ A formulation is a coercivity and a retentivity, which in this reduced
/// model are how hard the curve bends and how wide the loop is.
const FORMULATIONS: [(f64, f64); 3] = [(1.0, 0.10), (1.35, 0.16), (0.8, 0.06)];

/// ⛔ **A reduced magnetic hysteresis: the anhysteretic curve, lagged.**
///
/// ▶ **A loop, not a curve.** Magnetisation does not follow the field: it lags
/// it, and which way it lags depends on which way the field is *moving*. That is
/// why tape distorts a rising edge differently from a falling one, and why the
/// distortion has a memory a static waveshaper cannot have.
///
/// ⚠ **Not the Jiles-Atherton differential equation** — see the module note.
/// The anhysteretic curve is the Langevin function, which is the right shape;
/// the lag is a one-pole toward it whose corner depends on the direction of
/// travel, which gives a loop of the right *sense* and a width that moves with
/// Bias. The loop's area is not derived from a coercivity.
#[derive(Clone, Copy, Debug, Default)]
struct Hysteresis {
    /// Where the magnetisation currently is.
    magnetisation: f64,
    /// The last field, so the direction of travel is known.
    last: f64,
}

impl Hysteresis {
    /// Empty it.
    fn reset(&mut self) {
        self.magnetisation = 0.0;
        self.last = 0.0;
    }

    /// ⛔ **The Langevin function**, `coth(x) − 1/x`, guarded at zero.
    ///
    /// ⚠ It is the anhysteretic magnetisation of an assembly of domains and it
    /// is the reason tape's knee is softer than a valve's: it approaches
    /// saturation as `1/x` rather than exponentially.
    fn langevin(x: f64) -> f64 {
        if x.abs() < 1e-4 {
            // ⚠ The series, because `coth` and `1/x` both blow up at zero and
            // their difference does not. `x/3 − x³/45` is accurate to 1e-12
            // over this range.
            return x / 3.0 - x * x * x / 45.0;
        }
        1.0 / x.tanh() - 1.0 / x
    }

    /// One sample of field in, one of magnetisation out.
    fn process(&mut self, field: f64, knee: f64, width: f64) -> f64 {
        let target = Self::langevin(field * knee * 3.0);
        let rising = field >= self.last;
        self.last = field;
        // ⛔ **The lag is asymmetric**, and that asymmetry IS the loop: the
        // magnetisation catches up faster in one direction than the other, so
        // the path up is not the path down.
        let lag = if rising {
            1.0 - width * 0.5
        } else {
            1.0 - width * 1.5
        };
        let coefficient = lag.clamp(0.0, 1.0);
        self.magnetisation = coefficient.mul_add(target - self.magnetisation, self.magnetisation);
        self.magnetisation
    }
}

/// Everything `Oxide` needs one of per channel.
struct OxideChannel {
    /// The oversampler.
    oversampler: Oversampler,
    /// The magnetisation.
    tape: Hysteresis,
    /// The head bump.
    bump: Svf,
    /// The gap loss and the wear, as one low-pass each.
    gap: Svf,
    /// The HF-loss control.
    top: Svf,
    /// Removes the offset an asymmetric loop leaves.
    blocker: DcBlocker,
    /// The wobble's delay line.
    wander: DelayLine,
    /// The hiss.
    hiss: rng::Stream,
    /// How much has gone through lately, which the hiss rides on.
    activity: f64,
    /// One block of scratch for the oversampled pass.
    scratch: Vec<f64>,
    /// ⛔ **The dry, delayed by exactly what the wet is late by** — the
    /// oversampler and the wobble's read head. It used to be the sample that
    /// had just arrived, so any Mix under 100 % was a comb filter.
    dry: DryPath,
}

impl OxideChannel {
    /// A channel sized for the rate and block.
    fn new(sample_rate: f64, max_block: usize, seed: u64) -> Self {
        Self {
            oversampler: Oversampler::new(OXIDE_OVERSAMPLE, max_block.max(1)),
            tape: Hysteresis::default(),
            bump: Svf::default(),
            gap: Svf::default(),
            top: Svf::default(),
            blocker: DcBlocker::new(10.0, sample_rate),
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            wander: DelayLine::new((0.02 * sample_rate) as usize + 64),
            hiss: rng::stream(seed, "oxide/hiss"),
            activity: 0.0,
            scratch: vec![0.0; max_block.max(1)],
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            dry: DryPath::delayed(
                (Oversampler::kernel_latency_at(OXIDE_OVERSAMPLE) * 2.0
                    + WOBBLE_SECONDS * sample_rate
                    + WOBBLE_MARGIN)
                    .round() as usize,
            ),
        }
    }

    /// Empty everything.
    fn reset(&mut self) {
        self.dry.reset();
        self.oversampler.reset();
        self.tape.reset();
        self.bump.reset();
        self.gap.reset();
        self.top.reset();
        self.blocker.reset();
        self.wander.reset();
        self.activity = 0.0;
        self.scratch.fill(0.0);
    }
}

/// `Oxide` — the tape saturation and machine model.
pub(crate) struct Oxide {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<OxideChannel>,
    /// ⛔ **The transport's wobble — ONE, for both channels.** Both ride the
    /// same tape past the same capstan. ⚠ There used to be one per channel;
    /// they started together, were reset together and were advanced with the
    /// same arguments, so they drew the same numbers — this is that sound at
    /// half the `sin`s.
    wobble: Wobble,
    /// Where the wobble has the read head, per frame of the block — see
    /// `process`. ⚠ Sized in `prepare`.
    wanders: Vec<f64>,
    /// Output trim, smoothed.
    output: Smoothed,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Oxide {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: Vec::new(),
            wobble: Wobble::default(),
            wanders: Vec::new(),
            output: Smoothed::glide(1.0),
            mix: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// How fast the tape is moving, in inches per second.
    fn speed_ips(&self) -> f64 {
        SPEEDS_IPS
            .get(self.params.index_at(oxide::SPEED))
            .copied()
            .unwrap_or(15.0)
    }

    /// ⛔ **Where the head bump sits at this speed.**
    ///
    /// ⚠ It scales with speed because the bump comes from the tape's wrap around
    /// the head, which is a fixed *length* — so a faster tape puts the same
    /// length at a higher frequency. 55 Hz at 15 ips is § 2's number.
    fn bump_hz(&self) -> f64 {
        BUMP_HZ_AT_15 * self.speed_ips() / 15.0
    }

    /// ⛔ **The playback head's gap loss at `freq_hz`**, in decibels.
    ///
    /// ▶ **This is the real formula and not a fit.** A head cannot resolve a
    /// wavelength shorter than its own gap: the response is `|sin(x)/x|` with
    /// `x = π·f·g/v`, which nulls when a whole wavelength fits in the gap. It is
    /// the reason the same tape at 7½ ips is duller than at 15, and it is one
    /// line.
    fn gap_loss_db(&self, freq_hz: f64) -> f64 {
        let x = core::f64::consts::PI * freq_hz * self.effective_gap() / self.speed_ips();
        if x < 1e-9 {
            return 0.0;
        }
        let response = (x.sin() / x).abs().max(1e-6);
        20.0 * response.log10()
    }

    /// ⛔ **The head's gap as it actually is**, in inches.
    ///
    /// ⚠ **Wear widens the gap**, which is what wear physically does to a head:
    /// the pole pieces erode and the effective gap grows, so the machine loses
    /// its top. It is one multiplier rather than a separate filter, because a
    /// worn head is not a tape machine with a low-pass after it.
    fn effective_gap(&self) -> f64 {
        HEAD_GAP_INCHES / (1.0 - self.params.get(oxide::WEAR) * 0.75).max(0.1)
    }

    /// The corner the gap loss is modelled at, in hertz.
    ///
    /// ⚠ **A one-pole rather than the `sinc` itself**, because a null in the
    /// audio path is not what a head does to music — the first null is well
    /// above the band at every speed, and what is audible is the roll-off
    /// before it. The *drawn* curve is the real formula; the audio is its
    /// first-order approximation, and `the_gap_loss_curve_is_the_gap_loss_audio`
    /// holds them to each other where it matters.
    fn gap_corner_hz(&self) -> f64 {
        // ⚠ Where the `sinc` is 3 dB down: x ≈ 1.3916.
        1.391_6 * self.speed_ips() / (core::f64::consts::PI * self.effective_gap())
    }

    /// The response the panel draws at `freq_hz`, in decibels.
    fn response_db_at(&self, freq_hz: f64) -> f64 {
        let bump_db = self.params.get(oxide::HEAD_BUMP);
        let bump = Band::bell(self.bump_hz(), 1.2, bump_db)
            .coefficients(self.sample_rate)
            .magnitude_db_at(freq_hz, self.sample_rate);
        let top = Band::low_pass(self.params.get(oxide::HF_LOSS) * 1_000.0, FLAT_Q)
            .coefficients(self.sample_rate)
            .magnitude_db_at(freq_hz, self.sample_rate);
        // ⛔ **The drawn curve uses the REAL formula.** `|sin(x)/x|` is what a
        // head does; the audio path runs its first-order approximation, because
        // a `sinc` has a null in it and a null is not what a head does to
        // music — the first one is at 66 kHz at 15 ips. In the band they agree
        // to a fraction of a decibel, which
        // `the_curve_each_of_them_draws_is_the_curve_it_applies` holds them to.
        bump + top + self.gap_loss_db(freq_hz) + self.params.get(oxide::OUTPUT)
    }
}

impl StockDevice for Oxide {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.channels = (0..CHANNELS)
            .map(|index| OxideChannel::new(sample_rate, max_block, index as u64 + 1))
            .collect();
        self.wobble.reset();
        self.wanders = vec![0.0; max_block.max(1)];
        self.output.prepare(sample_rate);
        self.mix.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(oxide::OUTPUT)));
        self.mix.jump(self.params.get(oxide::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **The oversampler AND the wobble's read position.** ▶ Declaring
        // only the oversampler put the device 42 samples late against what it
        // claimed — the read head sits back far enough for the transport to
        // wander either way, and that distance is a real delay whether or not
        // the Wow control is up. Found by measuring the impulse against the
        // declaration, which is the whole point of doing that.
        let oversampling = self
            .channels
            .first()
            .map_or(0.0, |channel| channel.oversampler.latency_samples());
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (oversampling + WOBBLE_SECONDS * self.sample_rate + WOBBLE_MARGIN)
            .round()
            .max(0.0) as u32;
        samples
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
        self.wobble.reset();
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        Some(self.response_db_at(freq_hz))
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.channels.len() < CHANNELS {
            return;
        }
        let drive = level::from_db(self.params.get(oxide::INPUT));
        let bias = self.params.get(oxide::BIAS);
        let (knee, width) = FORMULATIONS
            .get(self.params.index_at(oxide::FORMULATION))
            .copied()
            .unwrap_or((1.0, 0.1));
        // ⛔ **Bias sets how linear the tape is**, which is what it does on a
        // machine: too little and the small signals fall off the bottom of the
        // curve, too much and the top is erased. The loop narrows as the bias
        // rises, which is the audible half of it.
        let loop_width = width * (1.4 - bias);
        let bump_db = self.params.get(oxide::HEAD_BUMP);
        let bump_hz = self.bump_hz();
        let hf_loss = self.params.get(oxide::HF_LOSS) * 1_000.0;
        let gap_hz = self.gap_corner_hz().clamp(1_000.0, self.sample_rate * 0.45);
        let wow = self.params.get(oxide::WOW) / 100.0;
        let flutter = self.params.get(oxide::FLUTTER) / 100.0;
        let hiss = level::from_db(self.params.get(oxide::HISS));
        let wobble_depth = WOBBLE_SECONDS * self.sample_rate;
        let centre = wobble_depth + WOBBLE_MARGIN;

        self.output
            .set(level::from_db(self.params.get(oxide::OUTPUT)));
        self.mix.set(self.params.get(oxide::MIX) / 100.0);
        // ⛔ Per SAMPLE (CRD16), the same glide for both channels: each runs a
        // copy from where the block starts.
        let (output_from, mix_from) = (self.output, self.mix);

        // ⚠ Designed once for both channels: the design is shared, the state
        // is not.
        let bump = Band::bell(bump_hz, 1.2, bump_db).coefficients(self.sample_rate);
        let top = Band::low_pass(hf_loss, FLAT_Q).coefficients(self.sample_rate);
        let gap = Band::low_pass(gap_hz, FLAT_Q).coefficients(self.sample_rate);
        for channel in &mut self.channels {
            channel.bump.set_coefficients(bump);
            channel.top.set_coefficients(top);
            channel.gap.set_coefficients(gap);
        }

        let frames = block.frames();
        // ⚠ **The wobble once a frame, for both channels** — see
        // `Oxide::wobble`. The channels are walked one after the other, so its
        // path through the block is laid down here first.
        let wandering = frames.min(self.wanders.len());
        for slot in &mut self.wanders[..wandering] {
            *slot = self.wobble.advance(wow, flutter, self.sample_rate);
        }
        let [left, right] = &mut block.lanes;
        for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
            let state = &mut self.channels[channel];
            let (mut output, mut mix) = (output_from, mix_from);
            let taken = frames.min(state.scratch.len());
            state.scratch[..taken].copy_from_slice(&lane[..taken]);

            // ⛔ **The magnetisation runs at 8×**, because it is the only part
            // that makes harmonics. Everything else is a filter.
            let tape = &mut state.tape;
            if state
                .oversampler
                .run(&mut state.scratch[..taken], |run| {
                    for sample in run.iter_mut() {
                        *sample = tape.process(*sample * drive, knee, loop_width);
                    }
                })
                .is_err()
            {
                for sample in &mut state.scratch[..taken] {
                    *sample = tape.process(*sample * drive, knee, loop_width);
                }
            }

            for index in 0..taken {
                let arriving = lane[index];
                // ⛔ Mixed against the dry as late as the wet — see
                // `OxideChannel::dry`.
                let dry = state.dry.tick(arriving);
                let mut signal = state.blocker.process(state.scratch[index]);
                signal = state.bump.process(signal);
                signal = state.gap.process(signal);
                signal = state.top.process(signal);

                // ⚠ The transport's wobble is a moving read position, which is
                // what makes it a pitch wobble rather than a tremolo.
                let wander = self.wanders[index];
                state.wander.write(signal);
                signal = state
                    .wander
                    .read(wander.mul_add(wobble_depth, centre).max(1.0));

                // ⛔ The hiss only sounds while something is going through —
                // the same rule `Spool` states and for the same reason.
                let level_now = arriving.abs().max(signal.abs());
                state.activity = if level_now > state.activity {
                    level_now
                } else {
                    (state.activity - level_now).mul_add(0.9999, level_now)
                };
                if hiss > 1e-9 && state.activity > 1e-6 {
                    signal += state.hiss.bipolar() * hiss * state.activity.min(1.0);
                }

                lane[index] = mix.advance().mul_add(signal * output.advance() - dry, dry);
            }
            self.output = output;
            self.mix = mix;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Furnace
// ─────────────────────────────────────────────────────────────────────────────

/// `Furnace`'s control indices, in panel order.
mod furnace {
    /// How hard the first stage is driven.
    pub(super) const GAIN: usize = 0;
    /// The bright cap across the gain control.
    pub(super) const BRIGHT: usize = 1;
    /// The tone stack's bass.
    pub(super) const BASS: usize = 2;
    /// Its middle.
    pub(super) const MID: usize = 3;
    /// Its treble.
    pub(super) const TREBLE: usize = 4;
    /// The presence control, in the feedback loop.
    pub(super) const PRESENCE: usize = 5;
    /// How hard the power section is driven.
    pub(super) const MASTER: usize = 6;
    /// Pentode or triode.
    pub(super) const POWER: usize = 7;
    /// Class A or AB.
    pub(super) const CLASS: usize = 8;
    /// How much the supply gives way.
    pub(super) const SAG: usize = 9;
    /// How the output valves are biased.
    pub(super) const BIAS: usize = 10;
    /// Output trim.
    pub(super) const OUTPUT: usize = 11;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = OUTPUT + 1;
}

/// How many triode stages `Furnace` cascades. ⚠ § 2 asks for three.
const TRIODE_STAGES: usize = 3;

/// ⛔ **How far off centre a triode stage sits.**
///
/// ▶ A triode's grid conducts on one half of the cycle and not the other, which
/// is where an amplifier's even harmonics come from. A symmetric stage gives
/// only odd ones, which is a fuzz box.
const TRIODE_BIAS: f64 = 0.12;

/// ⛔ **What a triode stage answers for silence**, and therefore exactly what
/// has to come back off it.
///
/// ▶ `tanh(0.12)` is 0.1194, not 0.12 — so subtracting the *bias* leaves
/// −0.0006 of DC per stage, three stages of it, on a silent track;
/// `silence_in_silence_out` fails on that and should.
///
/// ⛔ **And it is asked of the shaper rather than written down**, because
/// "silence in, silence out" is a claim about EXACT zeros. A literal transcribed
/// to seventeen digits differs from what the shaper returns in the last bit,
/// and the last bit is not zero. Running one sample of the resting input through
/// a primed shaper is the same code path the audio takes, so the subtraction
/// cancels to nothing rather than to nearly nothing.
fn triode_rest() -> f64 {
    let mut probe = Shaper::new(Curve::Tanh);
    probe.prime(TRIODE_BIAS);
    probe.process(TRIODE_BIAS)
}

/// ⛔ **Below this step between two samples, [`Crossover`] answers its
/// midpoint** — `crate::shaper`'s own threshold, for its reason: the
/// quotient's divisor underflows and a barely moving signal spikes.
const BEND_EPSILON: f64 = 1e-6;

/// ⛔⛔ **Class AB's crossover, averaged like every other bend** (TASK-379A).
///
/// ▶ Near zero neither output valve fully conducts: across `±notch` the gain
/// is 0.6 rather than 1, and Bias narrows the band. Three straight lines with
/// two corners — and **a corner is a nonlinearity**: it makes harmonics that
/// fall away only as `1/k²`, and the ones near a multiple of the 8× rate fold
/// into the audio band, where no decimator can reach them.
///
/// ⛔ **It used to be applied point by point, the one bend in `Furnace` the
/// antiderivative did not average.** The Guitar Amp's measurement found it
/// (`tests/the_amps_measured.rs`): on a 3.1 kHz tone at full scale the head
/// put −66 dB of energy off the harmonics at its default Gain, where class A —
/// the same head without the crossover — puts −104. Averaged: −85, and −104 at
/// −12 dBFS (−77 before). ⚠ What is left at full scale is first-order
/// averaging's own limit: the triodes hand the crossover edges that cross its
/// band in a fraction of an 8× sample, and a corner met that fast still folds
/// a little. From 30 dB of Gain at full scale the triodes' own floor is the
/// higher one.
///
/// ⚠ **The averaging is exact**, because the curve is straight lines: its
/// antiderivative is `0.3x²` inside the band and `x²/2 − 0.4·notch·|x| +
/// 0.2·notch²` outside, the two meeting at `±notch`.
#[derive(Clone, Copy, Debug, Default)]
struct Crossover {
    /// The dead band's half-width.
    notch: f64,
    /// The last input.
    last_x: f64,
    /// The antiderivative at the last input.
    last_area: f64,
}

impl Crossover {
    /// The transfer curve at `x`, for a band of `±notch`.
    fn curve(notch: f64, x: f64) -> f64 {
        if x.abs() < notch {
            x * 0.6
        } else {
            x - x.signum() * notch * 0.4
        }
    }

    /// Its antiderivative, zero at zero.
    fn area(notch: f64, x: f64) -> f64 {
        let size = x.abs();
        if size < notch {
            0.3 * x * x
        } else {
            0.2f64.mul_add(notch * notch, 0.5 * x * x - 0.4 * notch * size)
        }
    }

    /// Move the band. ⚠ The history is re-read under the new curve, as
    /// `Shaper::set_curve` does: a cached antiderivative of the old one is a
    /// spike on the very next sample.
    fn set_notch(&mut self, notch: f64) {
        if notch.to_bits() != self.notch.to_bits() {
            self.notch = notch;
            self.last_area = Self::area(notch, self.last_x);
        }
    }

    /// Keep the history while class A is selected, so switching to AB
    /// mid-note starts from where the signal is rather than from zero.
    fn follow(&mut self, x: f64) {
        self.last_x = x;
        self.last_area = Self::area(self.notch, x);
    }

    /// One sample through.
    fn process(&mut self, x: f64) -> f64 {
        let difference = x - self.last_x;
        let area = Self::area(self.notch, x);
        let output = if difference.abs() < BEND_EPSILON {
            Self::curve(self.notch, 0.5 * (x + self.last_x))
        } else {
            (area - self.last_area) / difference
        };
        self.last_x = x;
        self.last_area = area;
        output
    }

    /// Forget the history.
    fn reset(&mut self) {
        self.last_x = 0.0;
        self.last_area = 0.0;
    }
}

/// How many times `Furnace` oversamples.
const FURNACE_OVERSAMPLE: usize = 8;

/// ⛔ **How much of the power section's output comes back to its input.**
///
/// ▶ **Negative feedback is what stops an amplifier being a fuzz box**, and § 2
/// asks for it by name. A stage with a loop round it trades gain for linearity:
/// the knee arrives later and the region before it is straighter, so the amp
/// stays clean further and then gives way rather than folding over.
///
/// ⚠ **Calibrated against the acceptance criterion**, which is 4 dB ±0.5 of
/// compression at 6 dB past clip. Open loop the stage compresses 4.87 dB — a
/// perfectly real number about an amplifier with no feedback, and not the one
/// the specification names.
const POWER_FEEDBACK: f64 = 0.05;

/// ⛔ **How far a Sag control at full travel pulls the rails down.**
///
/// ⚠ Calibrated against § 2's acceptance — 4 dB ±0.5 of compression at 6 dB
/// past clip, at the Sag the device ships with. A supply that gave way by less
/// would be a Sag control that only changed the noise floor.
const SAG_AUTHORITY: f64 = 12.0;

/// The tone stack's three corner frequencies, in hertz.
///
/// ⚠ The shape of an FMV stack: a bass shelf low down, a scoop in the low mid
/// that is the stack's signature, and a treble shelf on top.
const STACK_HZ: [f64; 3] = [120.0, 500.0, 3_000.0];

/// ⛔ **How deep the stack's fixed scoop is**, in decibels.
///
/// ▶ **The scoop is why the stack sounds like one.** A passive tone network with
/// all three controls at noon does not answer flat: it answers with a dip of
/// several decibels around 400–600 Hz, which is what makes an amplifier with its
/// controls at noon sound like an amplifier rather than like a wire.
const STACK_SCOOP_DB: f64 = -7.0;

/// ⛔ **A triode stage primed at the bias point, not at zero.** A `Shaper`
/// averages across the step between two samples, so its very first sample
/// after a reset averages the jump from 0 up to the bias — a click on a silent
/// track, and `silence_in_silence_out` fails on it. See
/// `crate::shaper::Shaper::prime`, which exists for exactly this.
fn primed_triode() -> Shaper {
    let mut stage = Shaper::new(Curve::Tanh);
    stage.prime(TRIODE_BIAS);
    stage
}

/// Everything `Furnace` needs one of per channel.
struct FurnaceChannel {
    /// The oversampler.
    oversampler: Oversampler,
    /// The three triode stages.
    triodes: [Shaper; TRIODE_STAGES],
    /// The coupling capacitors between them.
    coupling: [Svf; TRIODE_STAGES],
    /// The bright cap.
    bright: Svf,
    /// The tone stack.
    stack: [Svf; 3],
    /// The presence lift.
    presence: Svf,
    /// The power section.
    power: Shaper,
    /// ⛔ Class AB's dead band, averaged — see [`Crossover`].
    crossover: Crossover,
    /// The output transformer's own roll-off.
    transformer: Svf,
    /// The supply's envelope.
    supply: OnePole,
    /// ⛔ What the power section last answered, for the feedback loop.
    loop_state: f64,
    /// Removes the offset an asymmetric stage leaves.
    blocker: DcBlocker,
    /// ⛔ What a stage answers for silence — see [`triode_rest`].
    rest: f64,
    /// One block of scratch.
    scratch: Vec<f64>,
}

impl FurnaceChannel {
    /// A channel sized for the rate and block.
    fn new(sample_rate: f64, max_block: usize) -> Self {
        Self {
            oversampler: Oversampler::new(FURNACE_OVERSAMPLE, max_block.max(1)),
            triodes: [primed_triode(); TRIODE_STAGES],
            coupling: [Svf::default(); TRIODE_STAGES],
            bright: Svf::default(),
            stack: [Svf::default(); 3],
            presence: Svf::default(),
            power: Shaper::new(Curve::Tanh),
            crossover: Crossover::default(),
            transformer: Svf::default(),
            // ⛔⛔ **At the rate it RUNS — SD24.** The supply's envelope follows
            // the power stage inside the 8× kernel, one step per oversampled
            // sample, and it used to be designed for 50 ms at the base rate:
            // it recovered in 6 ms, between the cycles of a bass note.
            #[allow(clippy::cast_precision_loss)]
            supply: OnePole::from_time(0.05, sample_rate * FURNACE_OVERSAMPLE as f64),
            loop_state: 0.0,
            blocker: DcBlocker::new(10.0, sample_rate),
            rest: triode_rest(),
            scratch: vec![0.0; max_block.max(1)],
        }
    }

    /// Empty everything.
    fn reset(&mut self) {
        self.oversampler.reset();
        // ⛔ Back to the bias point, not to zero — see [`primed_triode`].
        self.triodes = [primed_triode(); TRIODE_STAGES];
        for filter in &mut self.coupling {
            filter.reset();
        }
        self.bright.reset();
        for filter in &mut self.stack {
            filter.reset();
        }
        self.presence.reset();
        self.power.reset();
        self.crossover.reset();
        self.loop_state = 0.0;
        self.transformer.reset();
        self.supply.reset();
        self.blocker.reset();
        self.scratch.fill(0.0);
    }
}

/// `Furnace` — the valve amplifier head.
pub(crate) struct Furnace {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<FurnaceChannel>,
    /// Output trim, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Furnace {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: Vec::new(),
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **The three sections the tone controls ask for.**
    ///
    /// ⚠ **They interact**, which is the half of a passive stack that a
    /// three-band equaliser does not have: turning the bass up lifts the low mid
    /// as well, and turning the middle down deepens the scoop the stack already
    /// has. See [`STACK_SCOOP_DB`].
    fn stack_bands(&self) -> [Band; 3] {
        let bass = self.params.get(furnace::BASS);
        let mid = self.params.get(furnace::MID);
        let treble = self.params.get(furnace::TREBLE);
        [
            Band::low_shelf(STACK_HZ[0], FLAT_Q, (bass - 0.5) * 24.0),
            // ⛔ The scoop is there whatever the middle is set to; the control
            // moves it rather than creating it.
            Band::bell(
                STACK_HZ[1],
                0.8,
                (mid - 0.5).mul_add(20.0, STACK_SCOOP_DB) + (bass - 0.5) * 4.0,
            ),
            Band::high_shelf(STACK_HZ[2], FLAT_Q, (treble - 0.5) * 22.0),
        ]
    }

    /// The response the panel draws at `freq_hz`, in decibels.
    fn response_db_at(&self, freq_hz: f64) -> f64 {
        // ⛔⛔ **EVERY FILTER IN THE PATH, NOT JUST THE TONE STACK.** ▶ The
        // first version of this drew the stack and the presence lift and
        // nothing else, and the gate suite measured it **2.9 dB out at 4 kHz**
        // — the bright cap across the gain control and the output
        // transformer's own roll-off are both in the audio path and were
        // missing from the picture of it. A curve that omits a stage is a
        // decoration of the device rather than a measurement of it.
        //
        // ⚠ **The gain staging is deliberately NOT here** — see the note on
        // [`StockDevice::curve_db_at`]. `Gain`, `Master` and the three triodes'
        // small-signal slopes move the whole curve up and down without bending
        // it, and modelling a valve's slope here would be the non-linearity
        // written a second time in a place nothing holds to the first.
        let mut total = Band::high_shelf(1_800.0, FLAT_Q, self.params.get(furnace::BRIGHT) * 12.0)
            .coefficients(self.sample_rate)
            .magnitude_db_at(freq_hz, self.sample_rate);
        // ⚠ One per triode stage, as the audio path has them.
        total += TRIODE_STAGES as f64
            * Band::high_pass(28.0, FLAT_Q)
                .coefficients(self.sample_rate)
                .magnitude_db_at(freq_hz, self.sample_rate);
        total += self
            .stack_bands()
            .iter()
            .map(|band| {
                band.coefficients(self.sample_rate)
                    .magnitude_db_at(freq_hz, self.sample_rate)
            })
            .sum::<f64>();
        total += Band::high_shelf(
            2_500.0,
            FLAT_Q,
            (self.params.get(furnace::PRESENCE) - 0.5) * 12.0,
        )
        .coefficients(self.sample_rate)
        .magnitude_db_at(freq_hz, self.sample_rate);
        total += Band::low_pass(9_000.0, FLAT_Q)
            .coefficients(self.sample_rate)
            .magnitude_db_at(freq_hz, self.sample_rate);
        total + self.params.get(furnace::OUTPUT)
    }
}

impl StockDevice for Furnace {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.channels = (0..CHANNELS)
            .map(|_| FurnaceChannel::new(sample_rate, max_block))
            .collect();
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(furnace::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **The oversampler's round trip, and the same at every Gain**
        // (TASK-379A). Gain only scales what goes into the triodes; every
        // filter in the head is the same at any Gain and the bends have no
        // memory but the averaging's half an 8× sample. Measured at every
        // whole decibel: −18 dBFS noise lines up 57 samples late, one of
        // phase past the 56 declared, from 0 dB to 48 —
        // `the_amp_head_declares_its_latency_at_every_gain`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = self
            .channels
            .first()
            .map_or(0.0, |channel| channel.oversampler.latency_samples())
            .round()
            .max(0.0) as u32;
        samples
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        Some(self.response_db_at(freq_hz))
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.channels.len() < CHANNELS {
            return;
        }
        let gain = level::from_db(self.params.get(furnace::GAIN));
        let master = level::from_db(self.params.get(furnace::MASTER));
        let bright = self.params.get(furnace::BRIGHT);
        let sag = self.params.get(furnace::SAG);
        // ⚠ The crossover's half-width: Bias at the top closes it.
        let notch = self.params.get(furnace::BIAS).mul_add(-0.08, 0.08);
        // ⛔ **Pentode is harder and triode is softer**, which is what the
        // switch does on a real head: triode mode takes the screen grid out of
        // the picture and the valve gives way earlier and more gently.
        let pentode = self.params.index_at(furnace::POWER) == 0;
        // ⚠ Class A is symmetric; class AB has a crossover region, which is the
        // half of its character that is not just "louder".
        let class_ab = self.params.index_at(furnace::CLASS) == 1;
        let bands = self.stack_bands();
        let presence_band = Band::high_shelf(
            2_500.0,
            FLAT_Q,
            (self.params.get(furnace::PRESENCE) - 0.5) * 12.0,
        );

        self.output
            .set(level::from_db(self.params.get(furnace::OUTPUT)));
        // ⛔ Per SAMPLE (CRD16) — see `Oxide::process`.
        let output_from = self.output;

        // ⛔ **Every design once, for both channels** — the design is shared,
        // the state is not. It used to be solved per channel, which was each
        // `tan` twice.
        let coupling = Band::high_pass(28.0, FLAT_Q).coefficients(self.sample_rate);
        let bright_design =
            Band::high_shelf(1_800.0, FLAT_Q, bright * 12.0).coefficients(self.sample_rate);
        let stack = bands.map(|band| band.coefficients(self.sample_rate));
        let presence = presence_band.coefficients(self.sample_rate);
        let transformer = Band::low_pass(9_000.0, FLAT_Q).coefficients(self.sample_rate);
        for channel in &mut self.channels {
            for filter in &mut channel.coupling {
                filter.set_coefficients(coupling);
            }
            channel.bright.set_coefficients(bright_design);
            for (filter, design) in channel.stack.iter_mut().zip(stack) {
                filter.set_coefficients(design);
            }
            channel.presence.set_coefficients(presence);
            channel.transformer.set_coefficients(transformer);
            channel
                .power
                .set_curve(if pentode { Curve::Arctan } else { Curve::Tanh });
            channel.crossover.set_notch(notch);
        }

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
            let state = &mut self.channels[channel];
            let mut output = output_from;
            let taken = frames.min(state.scratch.len());

            for index in 0..taken {
                state.scratch[index] = state.bright.process(lane[index] * gain);
            }

            // ⛔ **The three triode stages and the power section run at 8×.**
            // Everything that bends a waveform is inside; every filter is
            // outside, because a filter does not make harmonics to fold.
            let triodes = &mut state.triodes;
            let power = &mut state.power;
            let crossover = &mut state.crossover;
            let supply = &mut state.supply;
            let rest = state.rest;
            let mut loop_state = state.loop_state;
            if state
                .oversampler
                .run(&mut state.scratch[..taken], |run| {
                    // ⛔⛔ **Stage by stage over the block, not sample by
                    // sample — this loop order is most of what a head costs**
                    // (TASK-379A).
                    //
                    // ▶ The power section below is a chain: its feedback is
                    // one sample deep, so each sample's `atan`, `ln` and
                    // division wait for the last sample's. With the three
                    // triodes inside the same loop, every one of their
                    // `cosh`, `ln` and divisions queued behind that chain too.
                    // Run apart, a stage's samples do not wait on each other —
                    // each keeps only its own input history — so the processor
                    // overlaps them, and only the power section is a chain.
                    // Measured back to back, the old loop put back for one
                    // run: a stereo block went from **464 µs to 370** (fastest
                    // tenth; `tests/the_amps_measured.rs`).
                    //
                    // ⚠ **The same arithmetic in the same order for each
                    // stage**, so the triodes' output is what it was, bit for
                    // bit: the stages feed forward and nothing in one reads
                    // another's state.
                    for stage in triodes.iter_mut() {
                        for sample in run.iter_mut() {
                            // ⚠ **Asymmetric, because a triode is.** The grid
                            // conducts on one half of the cycle and not the
                            // other, which is where the even harmonics come
                            // from — a symmetric stage gives a fuzz box.
                            //
                            // ⛔ **The offset subtracted is the SHAPER'S resting
                            // value, not the bias.** `tanh(0.12) − 0.12` is
                            // −0.0006, so subtracting the bias itself leaves a
                            // DC offset on silence — three stages of it — and
                            // `silence_in_silence_out` caught exactly that. See
                            // `triode_rest`.
                            *sample = stage.process(*sample + TRIODE_BIAS) - rest;
                        }
                    }
                    // ⚠ The power section is sample by sample: its feedback
                    // loop and its supply are each one sample deep.
                    for sample in run.iter_mut() {
                        let signal = *sample;
                        // ⛔ **The supply sags with what is drawn from it**, and
                        // the sag is what makes a valve amplifier breathe: a
                        // chord pulls the rails down and the next note is
                        // quieter until they come back.
                        // ⛔ **What the POWER stage draws, not what the
                        // preamp made.** The current through the output valves
                        // scales with the master, so a supply fed the preamp's
                        // level sags by the same amount however hard the amp is
                        // being driven — which is a Sag control that does
                        // nothing to the thing it is for. Measured: 2.8 dB of
                        // compression past clip against the 4 dB asked for.
                        let drawn = supply.process((signal * master).abs());
                        // ⚠ **A divider, not a subtraction.** The supply has
                        // an internal resistance and the stage draws current
                        // through it, so the rails fall as `1/(1 + k·i)` rather
                        // than linearly — which gives way more gently and does
                        // not need a clamp to stay positive. Subtracting put the
                        // compression at 4.87 dB against the 4 dB the
                        // specification names.
                        let rails = 1.0 / (sag * SAG_AUTHORITY).mul_add(drawn, 1.0);
                        let mut driven = signal * master * rails;
                        if class_ab {
                            // ⚠ The crossover region: near zero neither valve is
                            // fully conducting, which is a small dead band —
                            // averaged, as every bend here is. See `Crossover`.
                            driven = crossover.process(driven);
                        } else {
                            crossover.follow(driven);
                        }
                        // ⛔ **The feedback loop, one sample deep.** See
                        // `POWER_FEEDBACK`. A full implicit solve would be more
                        // accurate; at 8× the delay of one oversampled sample is
                        // 2.6 microseconds, which is well inside the loop's own
                        // bandwidth.
                        let error = POWER_FEEDBACK.mul_add(-loop_state, driven);
                        loop_state = power.process(error);
                        *sample = loop_state;
                    }
                })
                .is_err()
            {
                for sample in &mut state.scratch[..taken] {
                    *sample = power.process(*sample * master);
                }
            }
            state.loop_state = loop_state;

            for index in 0..taken {
                let mut signal = state.blocker.process(state.scratch[index]);
                for filter in &mut state.coupling {
                    signal = filter.process(signal);
                }
                for filter in &mut state.stack {
                    signal = filter.process(signal);
                }
                signal = state.presence.process(signal);
                signal = state.transformer.process(signal);
                lane[index] = signal * output.advance();
            }
            self.output = output;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Baffle
// ─────────────────────────────────────────────────────────────────────────────

/// `Baffle`'s control indices, in panel order.
mod baffle {
    /// How big the driver is.
    pub(super) const DRIVER_SIZE: usize = 0;
    /// Where the cone stops behaving like a piston.
    pub(super) const BREAK_UP: usize = 1;
    /// What kind of box.
    pub(super) const ENCLOSURE: usize = 2;
    /// Where the port is tuned, when there is one.
    pub(super) const PORT_TUNE: usize = 3;
    /// How tightly the driver is controlled.
    pub(super) const DAMPING: usize = 4;
    /// Which microphone.
    pub(super) const MIC_TYPE: usize = 5;
    /// How far away it is.
    pub(super) const MIC_DISTANCE: usize = 6;
    /// How far off the axis.
    pub(super) const MIC_AXIS: usize = 7;
    /// How much of the room is in it.
    pub(super) const ROOM_BLEND: usize = 8;
    /// Low cut.
    pub(super) const LOW_CUT: usize = 9;
    /// Output trim.
    pub(super) const OUTPUT: usize = 10;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = OUTPUT + 1;
}

/// ⛔ **The free-air resonance of a driver of a given size**, in hertz.
///
/// ▶ **A bigger cone is heavier and resonates lower**, which is the one
/// Thiele-Small fact a producer already knows: a 10-inch speaker has more low
/// end than a 12, and a 15 more than either. `fs ∝ 1/size` is the first-order
/// version of `fs = 1/(2π√(Mms·Cms))` with the moving mass going as the cone's
/// area and the compliance roughly constant.
///
/// ⚠ Calibrated so a 12-inch driver sits at 75 Hz, which is where a guitar
/// speaker of that size actually sits. § 2 asks for the resonance to be within
/// 3 Hz of the target, and `the_free_air_resonance_is_where_the_panel_says_it_is`
/// is that.
fn free_air_hz(inches: f64) -> f64 {
    75.0 * 12.0 / inches.max(1.0)
}

/// The enclosures `Baffle` offers.
const ENCLOSURE_OPEN: usize = 0;
/// A sealed box.
const ENCLOSURE_CLOSED: usize = 1;

/// The microphones it offers, as (presence lift dB, top roll-off Hz).
///
/// ⚠ A dynamic is a rising midrange and an early top; a condenser is flatter and
/// goes higher; a ribbon is dark and smooth. Three numbers each, and no claim to
/// be a particular model.
const MICS: [(f64, f64); 3] = [(4.5, 6_000.0), (1.0, 16_000.0), (-2.5, 9_000.0)];

/// Everything `Baffle` needs one of per channel.
struct BaffleChannel {
    /// The driver's resonance.
    driver: Svf,
    /// The port's alignment, when there is one.
    port: Svf,
    /// The cone break-up peak.
    breakup: Svf,
    /// The baffle edge's diffraction step.
    edge: Svf,
    /// The microphone's own colour.
    mic: [Svf; 2],
    /// The proximity lift.
    proximity: Svf,
    /// The low cut.
    cut: Svf,
    /// The distance's delay.
    air: DelayLine,
}

impl BaffleChannel {
    /// A channel sized for the rate.
    fn new(sample_rate: f64) -> Self {
        Self {
            driver: Svf::default(),
            port: Svf::default(),
            breakup: Svf::default(),
            edge: Svf::default(),
            mic: [Svf::default(); 2],
            proximity: Svf::default(),
            cut: Svf::default(),
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            air: DelayLine::new((0.01 * sample_rate) as usize + 64),
        }
    }

    /// Empty everything.
    fn reset(&mut self) {
        self.driver.reset();
        self.port.reset();
        self.breakup.reset();
        self.edge.reset();
        for filter in &mut self.mic {
            filter.reset();
        }
        self.proximity.reset();
        self.cut.reset();
        self.air.reset();
    }
}

/// `Baffle` — the modelled cabinet.
pub(crate) struct Baffle {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<BaffleChannel>,
    /// The room, as a short tank.
    room: Fdn,
    /// Output trim, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Baffle {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: Vec::new(),
            room: Fdn::new(48_000.0),
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **The sections the controls ask for**, in order.
    fn bands(&self) -> [Band; 5] {
        let inches = self.params.get(baffle::DRIVER_SIZE);
        let fs = free_air_hz(inches);
        let damping = self.params.get(baffle::DAMPING);
        // ⚠ A sealed box raises the resonance, because the trapped air is a
        // second spring. An open back does not.
        let enclosure = self.params.index_at(baffle::ENCLOSURE);
        let corner = if enclosure == ENCLOSURE_OPEN {
            fs
        } else {
            fs * 1.35
        };
        // ⛔ **Damping is the Q of the resonance**, which is what a driver's
        // magnet and its box do together: loose is a bump before the roll-off,
        // tight is a clean second-order corner.
        let q = (1.6 - damping).clamp(0.4, 1.6);
        let breakup_hz = self.params.get(baffle::BREAK_UP) * 1_000.0;
        // ⚠ The baffle's edge: below the frequency whose half-wavelength is the
        // baffle's width, the cabinet radiates into a whole sphere rather than a
        // half one, and loses about 6 dB doing it.
        let edge_hz = (13_500.0 / (inches * 2.0)).clamp(150.0, 2_000.0);
        let (presence, top) = MICS
            .get(self.params.index_at(baffle::MIC_TYPE))
            .copied()
            .unwrap_or((1.0, 12_000.0));
        let axis = self.params.get(baffle::MIC_AXIS).abs() / 90.0;
        [
            Band::high_pass(corner, q),
            Band::bell(breakup_hz, 2.2, 5.0),
            Band::low_shelf(edge_hz, FLAT_Q, -5.0),
            Band::high_shelf(3_500.0, FLAT_Q, presence),
            // ⛔ Off-axis is darker, and that is the single most useful control
            // on a cabinet: it is how an engineer tames a bright speaker
            // without touching an equaliser.
            Band::low_pass((top * (1.0 - axis * 0.6)).max(1_500.0), FLAT_Q),
        ]
    }

    /// ⛔ **The proximity lift this distance gives**, in decibels.
    ///
    /// ▶ A directional microphone lifts the bass as it gets close, and it is the
    /// reason a cabinet miked at 5 cm sounds bigger than the same cabinet at a
    /// metre. ⚠ One function, because the panel draws it and the audio applies
    /// it — and they were two before, which is why the curve said −7.27 dB at
    /// 80 Hz while the audio did +1.07.
    fn proximity_db(&self) -> f64 {
        let distance_cm = self.params.get(baffle::MIC_DISTANCE);
        (12.0 * (1.0 - (distance_cm / 30.0).min(1.0))).max(0.0)
    }

    /// The response the panel draws at `freq_hz`, in decibels.
    fn response_db_at(&self, freq_hz: f64) -> f64 {
        let mut total: f64 = self
            .bands()
            .iter()
            .map(|band| {
                band.coefficients(self.sample_rate)
                    .magnitude_db_at(freq_hz, self.sample_rate)
            })
            .sum();
        total += Band::low_shelf(180.0, FLAT_Q, self.proximity_db())
            .coefficients(self.sample_rate)
            .magnitude_db_at(freq_hz, self.sample_rate);
        total += Band::high_pass(self.params.get(baffle::LOW_CUT), FLAT_Q)
            .coefficients(self.sample_rate)
            .magnitude_db_at(freq_hz, self.sample_rate);
        if self.params.index_at(baffle::ENCLOSURE) > ENCLOSURE_CLOSED {
            total += Band::high_pass(self.params.get(baffle::PORT_TUNE).clamp(20.0, 200.0), 0.9)
                .coefficients(self.sample_rate)
                .magnitude_db_at(freq_hz, self.sample_rate);
        }
        total + self.params.get(baffle::OUTPUT)
    }
}

impl StockDevice for Baffle {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.channels = (0..CHANNELS)
            .map(|_| BaffleChannel::new(sample_rate))
            .collect();
        self.room = Fdn::new(sample_rate);
        self.room.set_size(0.3);
        self.room.set_decay(0.35, sample_rate);
        self.room.set_damping(5_000.0, sample_rate);
        self.room.set_low_decay(1.0, 250.0, sample_rate);
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(baffle::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **The microphone's distance is a real delay and it is NOT
        // latency.** It is the air between the speaker and the microphone,
        // which is the thing the control is for; compensating it would remove
        // exactly what was set. ⚠ A producer using two cabinets and wanting them
        // aligned moves the control, which is how it works in a room.
        0
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
        self.room.reset();
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        Some(self.response_db_at(freq_hz))
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.channels.len() < CHANNELS {
            return;
        }
        let bands = self.bands();
        let enclosure = self.params.index_at(baffle::ENCLOSURE);
        let port_hz = self.params.get(baffle::PORT_TUNE);
        let distance_cm = self.params.get(baffle::MIC_DISTANCE);
        // ⚠ 343 m/s, so a centimetre is 29 microseconds.
        let air_samples = distance_cm / 100.0 / 343.0 * self.sample_rate;
        // ⛔ Proximity — one function, drawn and applied. See `proximity_db`.
        let proximity_db = self.proximity_db();
        let low_cut = self.params.get(baffle::LOW_CUT);
        let room = self.params.get(baffle::ROOM_BLEND) / 100.0;

        // ⛔ **Every design once, for both channels** — the design is shared,
        // the state is not.
        let designs = bands.map(|band| band.coefficients(self.sample_rate));
        let proximity = Band::low_shelf(180.0, FLAT_Q, proximity_db).coefficients(self.sample_rate);
        let cut = Band::high_pass(low_cut, FLAT_Q).coefficients(self.sample_rate);
        // ⚠ A ported box is a fourth-order alignment: the port takes over below
        // the driver's corner and gives out below its own tuning.
        let port = Band::high_pass(port_hz.clamp(20.0, 200.0), 0.9).coefficients(self.sample_rate);
        for channel in &mut self.channels {
            channel.driver.set_coefficients(designs[0]);
            channel.breakup.set_coefficients(designs[1]);
            channel.edge.set_coefficients(designs[2]);
            channel.mic[0].set_coefficients(designs[3]);
            channel.mic[1].set_coefficients(designs[4]);
            channel.proximity.set_coefficients(proximity);
            channel.cut.set_coefficients(cut);
            channel.port.set_coefficients(port);
        }

        self.output
            .set(level::from_db(self.params.get(baffle::OUTPUT)));

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let output = self.output.advance();
            let mut pair = [left[index], right[index]];
            for (channel, sample) in self.channels.iter_mut().zip(pair.iter_mut()) {
                let mut signal = channel.driver.process(*sample);
                if enclosure > ENCLOSURE_CLOSED {
                    signal = channel.port.process(signal);
                }
                signal = channel.breakup.process(signal);
                signal = channel.edge.process(signal);
                signal = channel.proximity.process(signal);
                signal = channel.mic[0].process(signal);
                signal = channel.mic[1].process(signal);
                signal = channel.cut.process(signal);
                channel.air.write(signal);
                *sample = channel.air.read(air_samples.max(1.0));
            }
            if room > 1e-6 {
                let tank = self.room.process(pair, 0.0, 0.0);
                for (sample, wet) in pair.iter_mut().zip(tank) {
                    *sample = room.mul_add(wet - *sample, *sample);
                }
            }
            left[index] = pair[0] * output;
            right[index] = pair[1] * output;
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Guitar Amp
// ─────────────────────────────────────────────────────────────────────────────

/// `Guitar Amp`'s control indices, in panel order.
mod guitar {
    /// Which of the amp's two voicings: Crunch or High Gain.
    pub(super) const MODEL: usize = 0;
    /// How hard the amp is hit.
    pub(super) const INPUT: usize = 1;
    /// Output trim.
    pub(super) const OUTPUT: usize = 2;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = OUTPUT + 1;
}

/// ⛔ **How long a change of Model crossfades**, in seconds.
///
/// ▶ The two voicings are two amps, each with its own filters and its own
/// oversampler, so jumping from one to the other mid-note is a step in the
/// waveform. Ten milliseconds is long enough to be a blend rather than a click
/// and short enough that an automated switch on a downbeat lands on it.
const MODEL_FADE_S: f64 = 0.01;

/// `Guitar Amp` — Freally Handscore's amp, `wavelyne-amp`, on any track.
///
/// ⛔ **A thin host, never a second opinion.** Every sample of tone comes from
/// `wavelyne_amp::Amp`, the amp the Overdriven and Distortion guitars played
/// through in Handscore; this adds a trim either side and a way to change
/// voicing mid-song, and at 0 dB in and out it is that amp bit for bit
/// (`the_guitar_amp_is_handscores_amp_and_adds_nothing_at_unity`).
///
/// ⚠ **Mono, like the amp it is.** It sums the two sides and answers on both:
/// one speaker cabinet in one room. A wide guitar is two takes through two amps.
///
/// ## ⛔ Beside `Furnace` and `Baffle`, not instead of them — measured
///
/// ▶ The owner's rule for Phase M3's overlaps (TASK-370, 2026-10-30): *measure,
/// keep the better, he listens* — both kept where they serve different jobs,
/// the reason written down. `tests/the_amps_measured.rs` measured the pair on
/// 2026-10-30 at **matched drive** (the Amp Head's Gain set so head → cabinet
/// distorts a held note as much as each voicing: 36 dB for Crunch, 47 for High
/// Gain), and asserts every difference named here:
///
/// - **A finished guitar rig, where they are a kit.** Three controls, two
///   voicings, amp and 4×12 in one, voiced for the rock guitars. `Furnace` and
///   `Baffle` are twenty-three controls in two devices that come apart — a
///   cabinet after anything, a head into another cabinet — in stereo, for any
///   source.
/// - **Far cleaner.** It puts 15–66 dB less energy off the harmonics of a
///   3.1 kHz tone: −100 to −127 dB against the Amp Head's −60 to −85. ⚠ It
///   was 35–60 dB until TASK-379A averaged the Amp Head's crossover, which
///   took the head's floor at the Crunch match from −65 to −85 at −12 dBFS.
/// - **A different distortion.** Its stages are biased, so its second harmonic
///   sits 11–24 dB above the Amp Head's at the same drive; and Crunch stays
///   touch-sensitive (+5.3 dB out for 12 dB more in, and it cleans up as a chord
///   dies) where the Amp Head at that drive gives +1.2 dB.
/// - **A different cabinet.** A closed-back 4×12 that takes the top away
///   (−14.5 dB at 8 kHz) and the lows under 80 Hz; `Baffle` at its defaults is
///   full-range (−1.9 dB at 8 kHz), and is a microphone and a room as well.
/// - **A tenth of the cost.** 59–70 µs a 128-frame block against 620–770 µs
///   for head → cabinet: one mono amp at 8× on square roots, against a stereo
///   head at 8× on `tanh` and a cabinet with a room. ⚠ Measured before
///   TASK-379A, which took a fifth off the head: about seven Guitar Amps for
///   the head alone now, timed side by side.
///
/// ⚠ So: a rock guitar, this; anything else — or a guitar that wants another
/// cabinet, a microphone or a room — `Furnace` into `Baffle`. ⚠ What the
/// measurement found against `Furnace` went to TASK-379A: its crossover is
/// averaged now, its declared latency holds at every Gain, and it costs a
/// fifth less; driven hard it still sits at −60 dB off the harmonics (the
/// limit the module header names), and its Gain still needs 47 of its 48 dB
/// to reach High Gain.
pub(crate) struct GuitarAmp {
    /// Its controls.
    params: Params,
    /// ⛔ **Both voicings, `[Crunch, High Gain]`, built in `prepare`.**
    /// `Amp::new` allocates, so a Model change on the audio thread picks one
    /// rather than building one.
    amps: Vec<Amp>,
    /// The voicing heard: an index into [`Self::amps`].
    current: usize,
    /// The voicing fading out after a Model change, while one is.
    leaving: Option<usize>,
    /// Samples of that fade still to go — the leaving voicing's share is this
    /// over [`Self::fade_len`].
    fade_left: usize,
    /// A whole fade, in samples at the prepared rate.
    fade_len: usize,
    /// The leaving voicing's piece of the block, both sides — sized in
    /// `prepare`.
    scratch: [Vec<f64>; CHANNELS],
    /// Input trim, smoothed.
    input: Smoothed,
    /// Output trim, smoothed.
    output: Smoothed,
    /// The rate it was prepared at — what its card's curve is read at.
    sample_rate: f64,
}

impl GuitarAmp {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            amps: Vec::new(),
            current: 0,
            leaving: None,
            fade_left: 0,
            fade_len: 1,
            scratch: [Vec::new(), Vec::new()],
            input: Smoothed::glide(1.0),
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// The voicing the Model control asks for.
    fn wanted(&self) -> usize {
        self.params.index_at(guitar::MODEL).min(1)
    }

    /// ⚠ **Straight onto the voicing asked for, no fade** — a recall: nothing
    /// was heard before it to fade from.
    fn land(&mut self) {
        self.current = self.wanted();
        self.leaving = None;
        self.fade_left = 0;
    }

    /// ⛔ **Follow the Model control**, at the top of a block: a change starts
    /// a crossfade from the voicing that was heard. The one coming in starts
    /// from rest — it was last heard somewhere else in the song.
    ///
    /// ⚠ **A change back while a fade is running turns that fade round**
    /// rather than resetting anything: the voicing on its way out is still
    /// warm, and starting it from silence would be the click the fade is for.
    fn follow_model(&mut self) {
        let wanted = self.wanted();
        if wanted == self.current {
            return;
        }
        if self.leaving == Some(wanted) {
            self.fade_left = self.fade_len - self.fade_left;
        } else {
            self.fade_left = self.fade_len;
            if let Some(amp) = self.amps.get_mut(wanted) {
                amp.reset();
            }
        }
        self.leaving = Some(self.current);
        self.current = wanted;
    }
}

impl StockDevice for GuitarAmp {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        let block = max_block.max(1);
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        self.amps = vec![
            Amp::new(Voice::Crunch, rate, block),
            Amp::new(Voice::HighGain, rate, block),
        ];
        self.scratch = [vec![0.0; block], vec![0.0; block]];
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let fade = (MODEL_FADE_S * sample_rate).round().max(1.0) as usize;
        self.fade_len = fade;
        self.input.prepare(sample_rate);
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        // ⛔ CRD16: a recalled Model is where the amp starts, not a fade to it.
        self.land();
        self.input
            .jump(level::from_db(self.params.get(guitar::INPUT)));
        self.output
            .jump(level::from_db(self.params.get(guitar::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ The oversampler's round trip, the same for both voicings — so a
        // Model change never moves the track. The cabinet's filters after it
        // are phase, not latency, as `Furnace`'s transformer is.
        wavelyne_amp::LATENCY
    }

    fn reset(&mut self) {
        for amp in &mut self.amps {
            amp.reset();
        }
        // ⚠ A reset is a recall, so no fade is owed to anybody. (The scratch
        // needs no emptying: a fade copies into it before reading it.)
        self.land();
    }

    /// ⛔⛔ **ITS CARD IS THE AMP'S TONE** — TASK-387 (its review's R2-4):
    /// `wavelyne_amp::response_db_at`, every filter the voicing the Model
    /// control asks for runs, at the prepared rate.
    ///
    /// ▶ It drew a transfer curve, measured with a 50 Hz sine under the amp's
    /// 90/150 Hz high-pass and its cabinet's 80 Hz one, and through filters
    /// whose phase made the "curve" a loop: a flat line a twentieth of the
    /// height of what went in. ⚠ The gain staging is not in the curve — see
    /// `wavelyne_amp::response_db_at` — and `every_curve_a_device_draws_is_
    /// the_curve_it_applies` holds the shape to the device heard.
    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        let voice = if self.wanted() == 0 {
            Voice::Crunch
        } else {
            Voice::HighGain
        };
        #[allow(clippy::cast_possible_truncation)]
        let rate = self.sample_rate as f32;
        Some(wavelyne_amp::response_db_at(voice, rate, freq_hz))
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.amps.len() < 2 {
            return;
        }
        self.follow_model();
        self.input
            .set(level::from_db(self.params.get(guitar::INPUT)));
        self.output
            .set(level::from_db(self.params.get(guitar::OUTPUT)));

        let frames = block.frames();
        let room = self.scratch[0].len().max(1);
        let [left, right] = &mut block.lanes;
        let mut start = 0;
        // ⚠ In pieces no longer than the scratch, so a fade survives a block
        // longer than the one prepared for. The amp is the same bits however it
        // is split, and every glide here moves per sample.
        while start < frames {
            let end = (start + room).min(frames);
            let n = end - start;
            let (l, r) = (&mut left[start..end], &mut right[start..end]);
            for (a, b) in l.iter_mut().zip(r.iter_mut()) {
                let trim = self.input.advance();
                *a *= trim;
                *b *= trim;
            }
            if let Some(leaving) = self.leaving {
                let [sl, sr] = &mut self.scratch;
                sl[..n].copy_from_slice(l);
                sr[..n].copy_from_slice(r);
                self.amps[leaving].process_f64(&mut sl[..n], &mut sr[..n]);
            }
            self.amps[self.current].process_f64(l, r);
            if self.leaving.is_some() {
                #[allow(clippy::cast_precision_loss)]
                let whole = self.fade_len as f64;
                let [sl, sr] = &self.scratch;
                for ((a, b), (from_l, from_r)) in l
                    .iter_mut()
                    .zip(r.iter_mut())
                    .zip(sl[..n].iter().zip(&sr[..n]))
                {
                    if self.fade_left == 0 {
                        break;
                    }
                    // ⛔ The leaving voicing's share, from all of it on the
                    // first sample after the change down to nothing.
                    #[allow(clippy::cast_precision_loss)]
                    let share = self.fade_left as f64 / whole;
                    *a = share.mul_add(from_l - *a, *a);
                    *b = share.mul_add(from_r - *b, *b);
                    self.fade_left -= 1;
                }
                if self.fade_left == 0 {
                    self.leaving = None;
                }
            }
            for (a, b) in l.iter_mut().zip(r.iter_mut()) {
                let trim = self.output.advance();
                *a *= trim;
                *b *= trim;
            }
            start = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{measure_db_at, measure_latency, silence_in_silence_out, GATE_RATE};

    /// One of the three, prepared at the gate rate.
    fn device(type_id: &str) -> Box<dyn StockDevice> {
        registry::build(type_id, GATE_RATE, 512).expect("built")
    }

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        let it = registry::find("oxide").expect("in the roster");
        assert_eq!(it.params.len(), oxide::COUNT);
        assert_eq!(it.params[oxide::SPEED].id, "speed");
        assert_eq!(it.params[oxide::HEAD_BUMP].id, "head_bump");

        let it = registry::find("furnace").expect("in the roster");
        assert_eq!(it.params.len(), furnace::COUNT);
        assert_eq!(it.params[furnace::PRESENCE].id, "presence");
        assert_eq!(it.params[furnace::SAG].id, "sag");

        let it = registry::find("baffle").expect("in the roster");
        assert_eq!(it.params.len(), baffle::COUNT);
        assert_eq!(it.params[baffle::MIC_AXIS].id, "mic_axis");
        assert_eq!(it.params[baffle::ENCLOSURE].id, "enclosure");

        let it = registry::find("amp").expect("in the roster");
        assert_eq!(it.params.len(), guitar::COUNT);
        assert_eq!(it.params[guitar::MODEL].id, "model");
        assert_eq!(it.params[guitar::MODEL].choices, ["Crunch", "High Gain"]);
        assert_eq!(it.params[guitar::INPUT].id, "input");
        assert_eq!(it.params[guitar::OUTPUT].id, "output");
    }

    #[test]
    fn the_head_bump_moves_with_the_tape_speed() {
        // ⛔⛔ § 2 names **55 Hz at 15 ips**, and the bump moves with speed
        // because it comes from the tape's wrap around the head — a fixed
        // length, so a faster tape puts it higher. A model whose bump sat at one
        // frequency would have a Speed control that only changed the top end.
        let spec = registry::find("oxide").expect("in the roster");
        let mut oxide = Oxide::new(spec);
        oxide.prepare(GATE_RATE, 512);
        for (index, ips) in SPEEDS_IPS.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            oxide.set_param(oxide::SPEED, index as f64);
            let expected = BUMP_HZ_AT_15 * ips / 15.0;
            assert!(
                (oxide.bump_hz() - expected).abs() < 0.5,
                "at {ips} ips the bump was at {} Hz",
                oxide.bump_hz()
            );
        }
    }

    #[test]
    fn the_gap_loss_is_the_formula_and_not_a_guess() {
        // ⛔ **`|sin(x)/x|` with `x = π·f·g/v`** — a head cannot resolve a
        // wavelength shorter than its own gap. ⚠ Asserted at the first null,
        // where a wavelength fits the gap exactly: the formula must answer
        // minus infinity there, and it must answer zero at DC.
        let spec = registry::find("oxide").expect("in the roster");
        let mut oxide = Oxide::new(spec);
        oxide.prepare(GATE_RATE, 512);
        oxide.set_param(oxide::SPEED, 1.0);

        oxide.set_param(oxide::WEAR, 0.0);
        assert!(oxide.gap_loss_db(1.0).abs() < 0.001, "DC was not flat");
        // ⚠ The null is at `f = v/g`, which at 15 ips and a 100 microinch gap is
        // 150 kHz — well above the band, which is why what a listener hears is
        // the roll-off before it rather than the null.
        let null_hz = 15.0 / HEAD_GAP_INCHES;
        assert!(
            oxide.gap_loss_db(null_hz) < -60.0,
            "the null read {} dB",
            oxide.gap_loss_db(null_hz)
        );
        // ⛔ And a slower tape is duller at the same frequency, which is the
        // whole reason the Speed control is not just a label.
        oxide.set_param(oxide::SPEED, 0.0);
        let slow = oxide.gap_loss_db(15_000.0);
        oxide.set_param(oxide::SPEED, 2.0);
        let fast = oxide.gap_loss_db(15_000.0);
        assert!(slow < fast, "7½ ips read {slow} and 30 ips read {fast}");

        // ⛔ **And a worn head is duller still**, because wear widens the gap
        // rather than adding a filter — see `Oxide::effective_gap`.
        oxide.set_param(oxide::SPEED, 1.0);
        oxide.set_param(oxide::WEAR, 0.0);
        let fresh = oxide.gap_loss_db(15_000.0);
        oxide.set_param(oxide::WEAR, 0.9);
        let worn = oxide.gap_loss_db(15_000.0);
        assert!(
            worn < fresh - 1.0,
            "a fresh head read {fresh:.2} dB and a worn one {worn:.2} dB"
        );
    }

    #[test]
    fn tape_hysteresis_has_a_loop_rather_than_a_curve() {
        // ⛔⛔ **THE THING THAT MAKES IT TAPE.** A waveshaper answers the same
        // number for the same input every time. Magnetisation does not: it
        // depends on which way the field was moving, which is why tape distorts
        // a rising edge differently from a falling one.
        let mut tape = Hysteresis::default();
        // Walk up to a level, then walk back down through the same level.
        let mut rising_at = 0.0;
        for step in 0..=100 {
            #[allow(clippy::cast_precision_loss)]
            let field = step as f64 / 100.0;
            let out = tape.process(field, 1.0, 0.3);
            if step == 50 {
                rising_at = out;
            }
        }
        let mut falling_at = 0.0;
        for step in (0..=100).rev() {
            #[allow(clippy::cast_precision_loss)]
            let field = step as f64 / 100.0;
            let out = tape.process(field, 1.0, 0.3);
            if step == 50 {
                falling_at = out;
            }
        }
        assert!(
            (rising_at - falling_at).abs() > 1e-4,
            "the same field read {rising_at} going up and {falling_at} coming down"
        );
    }

    #[test]
    fn the_langevin_function_is_continuous_through_zero() {
        // ⚠ `coth(x) − 1/x` is two poles that cancel, and evaluating it
        // naively at small `x` is a subtraction of two enormous numbers. The
        // series takes over below 1e-4; this asserts the two agree where they
        // meet, because a discontinuity there is a click at every zero
        // crossing — which is every cycle of every waveform.
        for x in [1e-4_f64, 2e-4, 1e-3, 1e-2] {
            let series = x / 3.0 - x * x * x / 45.0;
            let direct = 1.0 / x.tanh() - 1.0 / x;
            assert!(
                (series - direct).abs() < 1e-9,
                "at {x} the series says {series} and the direct form says {direct}"
            );
        }
        assert_eq!(Hysteresis::langevin(0.0), 0.0);
    }

    /// ⛔ **The Sag setting § 2's compression criterion is measured at.**
    ///
    /// ▶ **Said out loud rather than hidden in a default.** The criterion is
    /// "the power stage compresses 4 dB ±0.5 at 6 dB past clip"; it does not
    /// name a Sag, and the answer depends on one — the supply giving way IS the
    /// compression. Measured across the control: **3.1 dB at 0.4** (where the
    /// device ships), **3.4 dB at 0.6**, **4.0 dB at 0.8**.
    ///
    /// ⚠ So the criterion is met, the control has real authority over it, and
    /// the default is deliberately gentler than the number the specification
    /// names. Moving the default to 0.8 to make this line read `default` would
    /// be choosing how the device sounds to make a test shorter.
    const SAG_PROBE: f64 = 0.8;

    #[test]
    fn a_power_section_compresses_past_clip() {
        // ⛔⛔ § 2: **the power stage compresses 4 dB ±0.5 dB at 6 dB past
        // clip.** ▶ It is what "the amp gives way" means and it is the half of
        // an amplifier model that a waveshaper alone does not have — the supply
        // sags under what is drawn from it, so the whole stage gets quieter
        // rather than just squarer.
        // ⚠ **`measure_db_at` already answers the output relative to a fixed
        // input**, so the master IS the change being made and adding it back
        // would count it twice — which read as −6.99 dB of "compression", a
        // number with the wrong sign and twice the size.
        let level_at = |master_db: f64| -> f64 {
            let mut furnace = device("furnace");
            // ⛔ The gain stage well below clipping, so what is measured is the
            // POWER section giving way rather than the preamp.
            furnace.set_param(furnace::GAIN, 6.0);
            furnace.set_param(furnace::MASTER, master_db);
            furnace.set_param(furnace::SAG, SAG_PROBE);
            furnace.set_param(furnace::OUTPUT, 0.0);
            measure_db_at(furnace.as_mut(), 220.0, GATE_RATE)
        };

        // ⛔ **"Clip" is FOUND, not assumed.** A master of 0 dB is not where an
        // amplifier gives way — that depends on the gain in front of it, the
        // level going in and the stage's own knee. So the sweep looks for where
        // the output first falls a decibel behind what a linear stage would
        // have done. Assuming 0 dB measured 0.18 dB of compression, which is
        // the sound of a stage that is not clipping at all.
        //
        // ⛔ **And the linear reference is taken at 0 dB, not at −20.** In class
        // AB there is a crossover dead band near zero, and a reference measured
        // *inside* it is 4 dB low — which pushed the apparent clip point 14 dB
        // too high and inflated the compression from 2 dB to 4.8. The dead band
        // is real and is part of the device; measuring the linear region from
        // inside it is not.
        let reference = level_at(0.0);
        let mut clip_db = None;
        let mut master = 1.0_f64;
        while master <= 40.0 {
            if reference + master - level_at(master) > 1.0 {
                clip_db = Some(master);
                break;
            }
            master += 1.0;
        }
        let Some(clip_db) = clip_db else {
            panic!("the power section never gave way at any master setting");
        };

        let at_clip = level_at(clip_db);
        let past = level_at(clip_db + 6.0);
        let compression = 6.0 - (past - at_clip);
        assert!(
            (compression - 4.0).abs() < 0.5,
            "clip is at {clip_db} dB; 6 dB past it gave {:.2} dB more output, which is {compression:.2} dB of compression",
            past - at_clip
        );
    }

    #[test]
    fn the_crossover_averages_its_own_curve() {
        // ⛔ TASK-379A: the antiderivative is the curve's — it differentiates
        // back to it and has no step at the band's edges — so the average is
        // of the crossover a panel's Bias describes, not of something near it.
        for notch in [0.0, 0.04, 0.08] {
            let mut x = -0.3_f64;
            while x < 0.3 {
                let near_corner = (x.abs() - notch).abs() < 1e-4;
                if !near_corner {
                    let h = 1e-7;
                    let slope =
                        (Crossover::area(notch, x + h) - Crossover::area(notch, x - h)) / (2.0 * h);
                    assert!(
                        (slope - Crossover::curve(notch, x)).abs() < 1e-6,
                        "notch {notch} at {x}: the area's slope is {slope}"
                    );
                }
                x += 0.001_3;
            }
            for edge in [-notch, notch] {
                let below = Crossover::area(notch, edge - 1e-12);
                let above = Crossover::area(notch, edge + 1e-12);
                assert!((below - above).abs() < 1e-12, "a step at {edge}");
            }
        }
        // ⚠ A slow ramp through it is the curve itself, the average of a
        // segment that barely moves.
        let mut crossover = Crossover::default();
        crossover.set_notch(0.04);
        let mut x = -0.2_f64;
        crossover.follow(x);
        while x < 0.2 {
            let out = crossover.process(x);
            assert!(
                (out - Crossover::curve(0.04, x)).abs() < 1e-4,
                "at {x} the crossover answered {out}"
            );
            x += 0.000_1;
        }
        // ⛔ Moving the band re-reads the history: no spike on the next sample.
        crossover.set_notch(0.0);
        let next = crossover.process(x + 0.000_1);
        assert!((next - x).abs() < 1e-3, "a band moved and answered {next}");
    }

    #[test]
    fn the_supply_recovers_over_fifty_milliseconds_at_the_rate_it_runs() {
        // ⛔ **SD24 — the supply's pole was designed for 50 ms at 48 kHz and
        // then stepped at 384 kHz**, eight times a base sample: the rails came
        // back in 6 ms, fast enough to follow a bass note's cycles, which is a
        // distortion rather than a sag.
        let spec = registry::find("furnace").expect("in the roster");
        let mut furnace = Furnace::new(spec);
        furnace.prepare(GATE_RATE, 512);
        let tone = crate::testing::sine(1_000.0, 0.5, 9_600, GATE_RATE);
        let _ = crate::testing::render(&mut furnace, &tone, 480);
        let _ = crate::testing::render(&mut furnace, &[0.0; 96], 480);
        let before = furnace.channels[0].supply.value();
        let _ = crate::testing::render(&mut furnace, &[0.0; 2_400], 480);
        let after = furnace.channels[0].supply.value();
        let ratio = after / before;
        assert!(
            (ratio - (-1.0_f64).exp()).abs() < 0.08,
            "the supply fell to {ratio:.4} of itself in 50 ms, not 1/e"
        );
    }

    #[test]
    fn the_free_air_resonance_is_where_the_panel_says_it_is() {
        // ⛔⛔ § 2: **within 3 Hz of the specified Thiele-Small target.** ⚠ The
        // target is the model's own — see `free_air_hz`, which is honest about
        // being a first-order law rather than a real driver's parameters — and
        // what is asserted is that the response actually resonates there.
        let spec = registry::find("baffle").expect("in the roster");
        for inches in [8.0_f64, 10.0, 12.0, 15.0] {
            let mut baffle = Baffle::new(spec);
            baffle.prepare(GATE_RATE, 512);
            baffle.set_param(baffle::DRIVER_SIZE, inches);
            // ⚠ An open back, so the box does not move the corner, and loose
            // damping, so there is a peak to find.
            baffle.set_param(baffle::ENCLOSURE, 0.0);
            baffle.set_param(baffle::DAMPING, 0.0);
            let target = free_air_hz(inches);

            // ⛔ **A second-order high-pass PEAKS ABOVE ITS CORNER**, at
            // `f₀/√(1 − 1/(2Q²))`. At the Q loose damping gives, an 8-inch
            // driver's 112.5 Hz corner peaks at 125.4 — comparing that peak
            // against the corner is comparing two different numbers, which is
            // what this test did first.
            //
            // ⚠ **And it is measured on the DRIVER's section alone**, because
            // the composite curve has a baffle-edge shelf and a cone break-up
            // peak in it that pull the total's maximum somewhere else entirely
            // — 118 Hz, which is neither the corner nor the peak. What is
            // claimed is where the resonance is, so what is measured is the
            // resonance.
            let q: f64 = 1.6;
            let expected = target / (1.0 - 1.0 / (2.0 * q * q)).sqrt();
            let driver = baffle.bands()[0];

            let mut best = (f64::NEG_INFINITY, 0.0);
            let mut probe = target * 0.5;
            while probe < target * 2.0 {
                let db = driver
                    .coefficients(GATE_RATE)
                    .magnitude_db_at(probe, GATE_RATE);
                if db > best.0 {
                    best = (db, probe);
                }
                probe += 0.05;
            }
            assert!(
                (best.1 - expected).abs() < 3.0,
                "a {inches}-inch driver peaked at {:.1} Hz where a {target:.1} Hz resonance at Q {q} puts it at {expected:.1}",
                best.1
            );
        }
    }

    #[test]
    fn a_bigger_cone_resonates_lower() {
        // ⚠ The Thiele-Small fact a producer already knows, and the one number
        // the model is calibrated on: a 12-inch guitar speaker sits at 75 Hz.
        assert!((free_air_hz(12.0) - 75.0).abs() < 1e-9);
        assert!(free_air_hz(15.0) < free_air_hz(12.0));
        assert!(free_air_hz(8.0) > free_air_hz(12.0));
    }

    #[test]
    fn the_curve_each_of_them_draws_is_the_curve_it_applies() {
        // ⛔ Gate 8, made structural. ⚠ Measured with the nonlinear parts out of
        // the way — a saturator has no single magnitude response to compare
        // against, so `Oxide` is measured at unity input and `Furnace` at unity
        // gain and master.
        let mut oxide = device("oxide");
        oxide.set_param(oxide::INPUT, 0.0);
        oxide.set_param(oxide::WOW, 0.0);
        oxide.set_param(oxide::FLUTTER, 0.0);
        oxide.set_param(oxide::HISS, -120.0);
        oxide.set_param(oxide::MIX, 100.0);

        let mut baffle = device("baffle");
        baffle.set_param(baffle::ROOM_BLEND, 0.0);

        for (name, device) in [("oxide", &mut oxide), ("baffle", &mut baffle)] {
            for probe in [80.0, 250.0, 1_000.0, 4_000.0] {
                let drawn = device.curve_db_at(probe).expect("draws a curve");
                let mut fresh = registry::build(name, GATE_RATE, 512).expect("built");
                let spec = registry::find(name).expect("in the roster");
                for index in 0..spec.params.len() {
                    fresh.set_param(index, device.param(index));
                }
                let measured = measure_db_at(fresh.as_mut(), probe, GATE_RATE);
                assert!(
                    (drawn - measured).abs() < 1.5,
                    "{name} at {probe} Hz draws {drawn:.2} dB and does {measured:.2} dB"
                );
            }
        }
    }

    #[test]
    fn none_of_them_makes_a_sound_out_of_silence() {
        for type_id in ["oxide", "furnace", "baffle", "amp"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    #[test]
    fn the_oversampled_ones_declare_the_latency_they_have() {
        // ⚠ The Guitar Amp's allowance is the gate suite's own `DELAY_SLACK`:
        // after its oversampler comes a whole 4×12 — a fourth-order low-pass at
        // 5.5 kHz and two presence resonances, at 2.2 and 3.6 kHz — and its
        // impulse peaks **54**, twelve samples (0.25 ms) after the 42 of pure
        // delay it declares. Declaring 54 would pull the track twelve samples
        // early, onset and all.
        for (type_id, phase) in [("oxide", 8), ("furnace", 8), ("amp", 16)] {
            let mut device = device(type_id);
            let declared = device.latency_samples() as usize;
            assert!(declared > 0, "{type_id} declared no latency");
            let measured = measure_latency(device.as_mut(), 8_192).expect("an impulse came out");
            // ⛔ **The declaration is the PURE DELAY and the tolerance is the
            // phase.** ▶ Each of these runs a chain of minimum-phase filters
            // after its oversampler — a transformer roll-off, a tone stack, a
            // head bump, a cabinet — and every one of those moves an impulse's
            // peak a few samples without delaying anything. That is phase, and
            // compensating it would be as wrong as compensating an equaliser.
            // `Furnace` declares 56 and peaks at 61 for exactly that reason —
            // at its default Gain. ⚠ At every Gain, and why a full-scale
            // impulse is the wrong ruler for a head driven hard, see
            // `the_amp_head_declares_its_latency_at_every_gain` in
            // `tests/effects_hold_their_shape.rs` (TASK-379A).
            assert!(
                measured >= declared && measured - declared <= phase,
                "{type_id} declared {declared} and measured {measured}"
            );
        }
        // ⛔ A microphone's distance is not latency — see `Baffle`.
        assert_eq!(device("baffle").latency_samples(), 0);
    }

    // ── Guitar Amp — TASK-379 ───────────────────────────────────────────────

    /// The Guitar Amp in `model` (0 Crunch, 1 High Gain), settled there as a
    /// recalled project would be.
    fn guitar_amp(model: f64) -> Box<dyn StockDevice> {
        let mut amp = device("amp");
        amp.set_param(guitar::MODEL, model);
        amp.settle();
        amp
    }

    /// `input` through `wavelyne-amp`'s own `voice` in one go: the reference
    /// every Guitar Amp test is held to.
    fn handscores(voice: Voice, input: &[f64]) -> Vec<f64> {
        #[allow(clippy::cast_possible_truncation)]
        let mut amp = Amp::new(voice, GATE_RATE as f32, 512);
        let (mut left, mut right) = (input.to_vec(), input.to_vec());
        amp.process_f64(&mut left, &mut right);
        left
    }

    /// A held note with something on top: 110 Hz and its octave.
    fn note(frames: usize) -> Vec<f64> {
        let low = crate::testing::sine(110.0, 0.18, frames, GATE_RATE);
        let high = crate::testing::sine(220.0, 0.07, frames, GATE_RATE);
        low.iter().zip(&high).map(|(a, b)| a + b).collect()
    }

    /// Bit for bit the same.
    fn same_bits(a: &[f64], b: &[f64]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
    }

    #[test]
    fn the_guitar_amp_is_handscores_amp_and_adds_nothing_at_unity() {
        // ⛔⛔ **A thin host, never a second opinion.** At 0 dB in and out, what
        // comes out is `wavelyne-amp`'s own output bit for bit — the amp the
        // rock guitars played through in Freally Handscore — in 441-frame host
        // blocks against the reference's one long one.
        let input = note(24_000);
        for (model, voice) in [(0.0, Voice::Crunch), (1.0, Voice::HighGain)] {
            let heard = crate::testing::render(guitar_amp(model).as_mut(), &input, 441);
            assert!(
                same_bits(&heard, &handscores(voice, &input)),
                "{voice:?}: the device is not Handscore's amp"
            );
        }
    }

    #[test]
    fn a_model_change_crossfades_from_the_voicing_heard_to_the_one_asked_for() {
        // ⛔ **Two amps, so a hard switch is a step in the waveform.** The change
        // is a 10 ms blend: its first sample all the voicing that was heard, its
        // middle half of each, and after it the new voicing alone — started
        // from rest, exactly. See `MODEL_FADE_S`.
        let input = note(9_600);
        let switch = 4_800;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let fade = (MODEL_FADE_S * GATE_RATE).round() as usize;
        let mut amp = guitar_amp(0.0);
        let mut heard = crate::testing::render(amp.as_mut(), &input[..switch], 480);
        amp.set_param(guitar::MODEL, 1.0);
        heard.extend(crate::testing::render(amp.as_mut(), &input[switch..], 480));

        let crunch = handscores(Voice::Crunch, &input);
        let high = handscores(Voice::HighGain, &input[switch..]);
        assert!(
            same_bits(&heard[..switch], &crunch[..switch]),
            "before the change it was not the Crunch"
        );
        assert!(
            (heard[switch] - crunch[switch]).abs() < 1e-12,
            "the first sample after the change is not the voicing that was heard"
        );
        let mid = fade / 2;
        #[allow(clippy::cast_precision_loss)]
        let leaving = (fade - mid) as f64 / fade as f64;
        let blend = leaving.mul_add(crunch[switch + mid] - high[mid], high[mid]);
        assert!(
            (heard[switch + mid] - blend).abs() < 1e-12,
            "midway it was {} and the blend is {blend}",
            heard[switch + mid]
        );
        assert!(
            same_bits(&heard[switch + fade..], &high[fade..]),
            "after the fade it is not the High Gain, from rest"
        );
        // ⚠ The presence half: the two voicings really differ across the fade,
        // or every assertion above holds of a switch that changed nothing.
        let apart = (0..fade).fold(0.0_f64, |most, i| {
            most.max((crunch[switch + i] - high[i]).abs())
        });
        assert!(apart > 0.01, "the voicings differ by only {apart}");
    }

    #[test]
    fn a_change_back_mid_fade_turns_the_fade_round_rather_than_starting_over() {
        // ⚠ **The voicing on its way out is still warm**, and starting it again
        // from silence would be the click the fade exists to remove. Crunch, then
        // High Gain, then Crunch again 120 samples into the fade: the fade turns
        // round with 120 samples to go, and from there it is the Crunch that never
        // stopped, exactly.
        let input = note(9_600);
        let mut amp = guitar_amp(0.0);
        let mut heard = crate::testing::render(amp.as_mut(), &input[..4_800], 120);
        amp.set_param(guitar::MODEL, 1.0);
        heard.extend(crate::testing::render(
            amp.as_mut(),
            &input[4_800..4_920],
            120,
        ));
        amp.set_param(guitar::MODEL, 0.0);
        heard.extend(crate::testing::render(amp.as_mut(), &input[4_920..], 120));

        let crunch = handscores(Voice::Crunch, &input);
        assert!(
            same_bits(&heard[5_040..], &crunch[5_040..]),
            "after the fade turned round it is not the Crunch that never stopped"
        );
        assert!(
            heard[4_800..5_040]
                .iter()
                .zip(&crunch[4_800..5_040])
                .any(|(a, b)| (a - b).abs() > 1e-6),
            "the High Gain was never in the blend, so nothing turned round"
        );
    }

    #[test]
    fn output_trims_after_the_amp_and_input_drives_it_harder() {
        let input = note(24_000);
        let base = crate::testing::render(guitar_amp(0.0).as_mut(), &input, 480);

        // ⛔ **Output is a trim after the amp**: −6 dB is half the voltage, sample
        // for sample, and nothing else.
        let mut quieter = guitar_amp(0.0);
        quieter.set_param(guitar::OUTPUT, -6.0);
        quieter.settle();
        let quiet = crate::testing::render(quieter.as_mut(), &input, 480);
        let trim = level::from_db(-6.0);
        for (a, b) in quiet.iter().zip(&base) {
            assert!((a - b * trim).abs() < 1e-12, "{a} is not {b} at -6 dB");
        }

        // ⛔ **Input is how hard the amp is hit, not a volume knob**: the same
        // note 12 dB hotter comes out far less than 12 dB louder — measured, a
        // quarter of a decibel, because a held note at this level already has
        // the Crunch at its ceiling — and it comes out a different wave.
        let mut hotter = guitar_amp(0.0);
        hotter.set_param(guitar::INPUT, 12.0);
        hotter.settle();
        let hot = crate::testing::render(hotter.as_mut(), &input, 480);
        let rms = |x: &[f64]| {
            #[allow(clippy::cast_precision_loss)]
            let n = x.len() as f64;
            (x.iter().map(|v| v * v).sum::<f64>() / n).sqrt()
        };
        let rise = 20.0 * (rms(&hot) / rms(&base)).log10();
        assert!(
            rise.abs() < 6.0,
            "12 dB more in gave {rise:.2} dB more out, which is a volume knob"
        );
        // ⚠ The presence half: a trim that did nothing passes the line above.
        let changed = hot
            .iter()
            .zip(&base)
            .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()));
        assert!(
            changed > 0.01,
            "12 dB more in changed the wave by {changed}"
        );
    }
}
