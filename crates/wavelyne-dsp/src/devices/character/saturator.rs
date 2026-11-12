// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Saturator
// ─────────────────────────────────────────────────────────────────────────────

use super::{saturator, FLAT_Q};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{DryPath, Params, Smoothed};
use crate::filter::{Band, DcBlocker, OnePole, Svf};
use crate::level;
use crate::oversample::Oversampler;

// `Wavelyne Saturator`'s control indices, in panel order.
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

/// How many times `Wavelyne Saturator` oversamples. ⚠ § 2 asks for 8×.
const SATURATOR_OVERSAMPLE: usize = 8;

/// ⛔ **How fast the normalising level follows the signal.**
///
/// ⚠ Slow, and deliberately: it has to be steady enough that the harmonic mix
/// does not move with every cycle, and quick enough to follow a performance.
/// Per sample rather than per block, so a fade does not step.
const SATURATOR_LEVEL_DECAY: f64 = 0.9995;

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

/// `Wavelyne Saturator` — saturation where the harmonics are chosen.
pub(crate) struct Saturator {
    /// Its controls.
    params: Params,
    /// One oversampler per channel. ⛔ Never shared — see `drive/mod.rs`.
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

impl Saturator {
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

/// The orders `Wavelyne Saturator`'s four controls weight, in panel order.
const SATURATOR_ORDERS: [usize; 4] = [2, 3, 5, 7];

/// ⛔ **The weighted basis, set up once a block.**
///
/// ⚠ Everything here but the input depends on the four weights and the Bias
/// alone, so it is solved when the block starts — the resting value and the
/// normaliser used to be re-solved for every OVERSAMPLED sample, eight times a
/// base sample, for numbers that cannot change inside a block.
#[derive(Clone, Copy, Debug)]
struct SaturatorBasis {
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
            for (index, order) in SATURATOR_ORDERS.into_iter().enumerate() {
                if weights[index].abs() > 1e-9 {
                    resting += weights[index] * chebyshev(order, bias);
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

impl StockDevice for Saturator {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.oversamplers = (0..CHANNELS)
            .map(|_| Oversampler::new(SATURATOR_OVERSAMPLE, max_block.max(1)))
            .collect();
        self.scratch = (0..CHANNELS).map(|_| vec![0.0; max_block.max(1)]).collect();
        self.dry_scratch = (0..CHANNELS).map(|_| vec![0.0; max_block.max(1)]).collect();
        self.levels = (0..CHANNELS).map(|_| vec![0.0; max_block.max(1)]).collect();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let kernel_late = Oversampler::kernel_latency_at(SATURATOR_OVERSAMPLE).round() as usize;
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
            .jump(level::from_db(self.params.get(saturator::OUTPUT)));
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
        let drive = level::from_db(self.params.get(saturator::DRIVE));
        let weights = [
            self.params.get(saturator::SECOND) / 100.0,
            self.params.get(saturator::THIRD) / 100.0,
            self.params.get(saturator::FIFTH) / 100.0,
            self.params.get(saturator::SEVENTH) / 100.0,
        ];
        let bias = self.params.get(saturator::BIAS) / 100.0 * 0.4;
        let basis = SaturatorBasis::new(weights, bias);
        let dynamics = self.params.get(saturator::DYNAMICS) / 100.0;
        let mix = self.params.get(saturator::MIX) / 100.0;
        self.output
            .set(level::from_db(self.params.get(saturator::OUTPUT)));
        // ⛔ Per SAMPLE (CRD16), the same glide for both channels: each runs a
        // copy from where the block starts.
        let output_from = self.output;
        let latency = self.latency_samples() as usize;

        for channel in 0..CHANNELS {
            self.tone[channel].set(
                Band::high_shelf(self.params.get(saturator::TONE), FLAT_Q, 6.0),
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
                self.level[channel] = self.level[channel].max(pre.abs()) * SATURATOR_LEVEL_DECAY
                    + pre.abs() * (1.0 - SATURATOR_LEVEL_DECAY);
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
                    for (group, scale) in run.chunks_mut(SATURATOR_OVERSAMPLE).zip(levels) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::character::test_util::device;
    use crate::testing::{render, sine, GATE_RATE};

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
    fn gilds_normaliser_does_not_step_where_the_host_splits_the_blocks() {
        // ⛔ **CRD11 — one normalising scale a block, taken from the block's
        // END.** The scale multiplies the harmonics back up, so a scale that
        // jumps at a block boundary is a step in the output at the boundary —
        // a click every 480 frames on a bass note, whose envelope ripples
        // within a cycle — and a different set of steps at every host period.
        let input = sine(80.0, 0.6, 24_000, GATE_RATE);
        let run = |block: usize| -> Vec<f64> {
            let mut saturator = device("saturator");
            saturator.set_param(saturator::THIRD, 60.0);
            saturator.set_param(saturator::FIFTH, 40.0);
            render(saturator.as_mut(), &input, block)
        };
        let reference = run(1);
        // ⚠ A NaN anywhere is a failure, not a zero: `f64::max` drops a NaN,
        // and an Wavelyne Saturator that answered NaN on every sample passed this once.
        assert!(
            reference.iter().all(|s| s.is_finite()),
            "Wavelyne Saturator answered NaN"
        );
        for block in [480_usize, 441] {
            let rendered = run(block);
            assert!(
                rendered.iter().all(|s| s.is_finite()),
                "Wavelyne Saturator answered NaN"
            );
            let worst = rendered
                .iter()
                .zip(&reference)
                .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
            assert!(
                worst < 1e-9,
                "Wavelyne Saturator in {block}-frame blocks differed from one frame at a time by {worst:.5}"
            );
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
            let mut saturator = device("saturator");
            saturator.set_param(saturator::DRIVE, 0.0);
            saturator.set_param(saturator::SECOND, 0.0);
            saturator.set_param(saturator::THIRD, 40.0);
            saturator.set_param(saturator::FIFTH, fifth);
            saturator.set_param(saturator::SEVENTH, 0.0);
            saturator.set_param(saturator::BIAS, 0.0);
            saturator.set_param(saturator::DYNAMICS, 0.0);
            saturator.set_param(saturator::MIX, 100.0);
            let out = render(saturator.as_mut(), &input, 128);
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
}
