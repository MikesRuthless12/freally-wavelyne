// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Tape
// ─────────────────────────────────────────────────────────────────────────────

use super::{tape, FLAT_Q};
use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{DryPath, Params, Smoothed, Wobble};
use crate::filter::{Band, DcBlocker, Svf};
use crate::oversample::Oversampler;
use crate::{level, rng};

// `Wavelyne Tape`'s control indices, in panel order.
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

/// ⛔ **The tape speeds `Wavelyne Tape` offers**, in inches per second.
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
/// wavelengths is a lower frequency. See [`Tape::bump_hz`].
const BUMP_HZ_AT_15: f64 = 55.0;

/// How many times `Wavelyne Tape` oversamples. ⚠ § 2 asks for 8×.
const TAPE_OVERSAMPLE: usize = 8;

/// ⛔ **How far the transport's wobble can pull the tape**, in seconds.
///
/// ⚠ A fixed physical displacement, not a fraction of anything: a capstan's
/// eccentricity does not know what is being recorded. ⛔ It is also **latency**,
/// because the read head has to sit that far back to have somewhere to wander
/// to — see `Tape::latency_samples`, which declares it.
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

/// Everything `Wavelyne Tape` needs one of per channel.
struct TapeChannel {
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

impl TapeChannel {
    /// A channel sized for the rate and block.
    fn new(sample_rate: f64, max_block: usize, seed: u64) -> Self {
        Self {
            oversampler: Oversampler::new(TAPE_OVERSAMPLE, max_block.max(1)),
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
                (Oversampler::kernel_latency_at(TAPE_OVERSAMPLE) * 2.0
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

/// `Wavelyne Tape` — the tape saturation and machine model.
pub(crate) struct Tape {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<TapeChannel>,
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

impl Tape {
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
            .get(self.params.index_at(tape::SPEED))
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
        HEAD_GAP_INCHES / (1.0 - self.params.get(tape::WEAR) * 0.75).max(0.1)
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
        let bump_db = self.params.get(tape::HEAD_BUMP);
        let bump = Band::bell(self.bump_hz(), 1.2, bump_db)
            .coefficients(self.sample_rate)
            .magnitude_db_at(freq_hz, self.sample_rate);
        let top = Band::low_pass(self.params.get(tape::HF_LOSS) * 1_000.0, FLAT_Q)
            .coefficients(self.sample_rate)
            .magnitude_db_at(freq_hz, self.sample_rate);
        // ⛔ **The drawn curve uses the REAL formula.** `|sin(x)/x|` is what a
        // head does; the audio path runs its first-order approximation, because
        // a `sinc` has a null in it and a null is not what a head does to
        // music — the first one is at 66 kHz at 15 ips. In the band they agree
        // to a fraction of a decibel, which
        // `the_curve_each_of_them_draws_is_the_curve_it_applies` holds them to.
        bump + top + self.gap_loss_db(freq_hz) + self.params.get(tape::OUTPUT)
    }
}

impl StockDevice for Tape {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.channels = (0..CHANNELS)
            .map(|index| TapeChannel::new(sample_rate, max_block, index as u64 + 1))
            .collect();
        self.wobble.reset();
        self.wanders = vec![0.0; max_block.max(1)];
        self.output.prepare(sample_rate);
        self.mix.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(tape::OUTPUT)));
        self.mix.jump(self.params.get(tape::MIX) / 100.0);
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
        let drive = level::from_db(self.params.get(tape::INPUT));
        let bias = self.params.get(tape::BIAS);
        let (knee, width) = FORMULATIONS
            .get(self.params.index_at(tape::FORMULATION))
            .copied()
            .unwrap_or((1.0, 0.1));
        // ⛔ **Bias sets how linear the tape is**, which is what it does on a
        // machine: too little and the small signals fall off the bottom of the
        // curve, too much and the top is erased. The loop narrows as the bias
        // rises, which is the audible half of it.
        let loop_width = width * (1.4 - bias);
        let bump_db = self.params.get(tape::HEAD_BUMP);
        let bump_hz = self.bump_hz();
        let hf_loss = self.params.get(tape::HF_LOSS) * 1_000.0;
        let gap_hz = self.gap_corner_hz().clamp(1_000.0, self.sample_rate * 0.45);
        let wow = self.params.get(tape::WOW) / 100.0;
        let flutter = self.params.get(tape::FLUTTER) / 100.0;
        let hiss = level::from_db(self.params.get(tape::HISS));
        let wobble_depth = WOBBLE_SECONDS * self.sample_rate;
        let centre = wobble_depth + WOBBLE_MARGIN;

        self.output
            .set(level::from_db(self.params.get(tape::OUTPUT)));
        self.mix.set(self.params.get(tape::MIX) / 100.0);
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
        // `Tape::wobble`. The channels are walked one after the other, so its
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
                // `TapeChannel::dry`.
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
                // the same rule `Wavelyne Tape Echo` states and for the same reason.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::GATE_RATE;

    #[test]
    fn the_head_bump_moves_with_the_tape_speed() {
        // ⛔⛔ § 2 names **55 Hz at 15 ips**, and the bump moves with speed
        // because it comes from the tape's wrap around the head — a fixed
        // length, so a faster tape puts it higher. A model whose bump sat at one
        // frequency would have a Speed control that only changed the top end.
        let spec = registry::find("tape").expect("in the roster");
        let mut tape = Tape::new(spec);
        tape.prepare(GATE_RATE, 512);
        for (index, ips) in SPEEDS_IPS.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            tape.set_param(tape::SPEED, index as f64);
            let expected = BUMP_HZ_AT_15 * ips / 15.0;
            assert!(
                (tape.bump_hz() - expected).abs() < 0.5,
                "at {ips} ips the bump was at {} Hz",
                tape.bump_hz()
            );
        }
    }

    #[test]
    fn the_gap_loss_is_the_formula_and_not_a_guess() {
        // ⛔ **`|sin(x)/x|` with `x = π·f·g/v`** — a head cannot resolve a
        // wavelength shorter than its own gap. ⚠ Asserted at the first null,
        // where a wavelength fits the gap exactly: the formula must answer
        // minus infinity there, and it must answer zero at DC.
        let spec = registry::find("tape").expect("in the roster");
        let mut tape = Tape::new(spec);
        tape.prepare(GATE_RATE, 512);
        tape.set_param(tape::SPEED, 1.0);

        tape.set_param(tape::WEAR, 0.0);
        assert!(tape.gap_loss_db(1.0).abs() < 0.001, "DC was not flat");
        // ⚠ The null is at `f = v/g`, which at 15 ips and a 100 microinch gap is
        // 150 kHz — well above the band, which is why what a listener hears is
        // the roll-off before it rather than the null.
        let null_hz = 15.0 / HEAD_GAP_INCHES;
        assert!(
            tape.gap_loss_db(null_hz) < -60.0,
            "the null read {} dB",
            tape.gap_loss_db(null_hz)
        );
        // ⛔ And a slower tape is duller at the same frequency, which is the
        // whole reason the Speed control is not just a label.
        tape.set_param(tape::SPEED, 0.0);
        let slow = tape.gap_loss_db(15_000.0);
        tape.set_param(tape::SPEED, 2.0);
        let fast = tape.gap_loss_db(15_000.0);
        assert!(slow < fast, "7½ ips read {slow} and 30 ips read {fast}");

        // ⛔ **And a worn head is duller still**, because wear widens the gap
        // rather than adding a filter — see `Tape::effective_gap`.
        tape.set_param(tape::SPEED, 1.0);
        tape.set_param(tape::WEAR, 0.0);
        let fresh = tape.gap_loss_db(15_000.0);
        tape.set_param(tape::WEAR, 0.9);
        let worn = tape.gap_loss_db(15_000.0);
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
}
