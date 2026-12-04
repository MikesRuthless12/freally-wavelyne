// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Spring
// ─────────────────────────────────────────────────────────────────────────────

use super::{spring, widen, ReverbChannel};
use crate::delay::{DelayLine, LagrangeKernel};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::fdn::Fdn;
use crate::filter::{Band, Dispersion, Svf};
use crate::level;
use crate::shaper::{Curve, Shaper};

/// The most frames the springs run as one piece — a host's usual block (TASK-655: a piece on
/// the stack, never a buffer).
const PIECE: usize = 128;

/// ⛔ **How many dispersive all-pass stages one of `Wavelyne Spring`'s springs has.**
///
/// ⚠ § 2 asks for "roughly 120", and 120 is what it takes: at the coefficient
/// below the chain gives about **38 ms of group delay at 500 Hz falling to
/// 7.6 ms at 4 kHz**, against the specification's 40 ms and 8 ms. The stage
/// count is the absolute delay and the coefficient is the *slope*; they are two
/// controls over one curve, which is why both are constants with the numbers
/// written down.
const SPRING_STAGES: usize = 120;

/// How many springs `Wavelyne Spring` can run.
const MAX_SPRINGS: usize = 3;

/// ⛔ **The dispersion pole** — see [`crate::filter::Dispersion`].
///
/// ⚠ **Solved rather than tuned by ear.** A first-order all-pass has group delay
/// `(1−a²)/(1+a²−2a·cos ω)`, and the ratio between 500 Hz and 4 kHz depends only
/// on `a`. This is the `a` for which that ratio is 5 — the specification's
/// 40 ms against 8 ms.
const SPRING_POLE: f64 = 0.780_649;

/// The rate [`SPRING_POLE`] is solved at.
const SPRING_REFERENCE_RATE: f64 = 48_000.0;

/// ⛔⛔ **A dispersion pole designed at 48 kHz, as the pole that does the same
/// in SECONDS at `sample_rate` — CRD20.**
///
/// ▶ A one-pole all-pass delays each frequency by a number of SAMPLES, and the
/// same pole was used at every rate: at 96 kHz a spring's chirp was half as
/// long as at 48, at 192 kHz a quarter. The pole is a corner frequency in
/// disguise — `tan(π·f_c/fs) = (1 − a)/(1 + a)` — so it is carried across as
/// that corner, which keeps the group delay in seconds within a few per cent
/// across the band at every rate the product opens, with the same number of
/// sections. ⚠ At 48 kHz it is the pole it was given, to the bit.
fn pole_at_rate(pole: f64, sample_rate: f64) -> f64 {
    if (sample_rate - SPRING_REFERENCE_RATE).abs() < 1e-9 {
        return pole;
    }
    let warped = (1.0 - pole) / (1.0 + pole);
    // ⚠ π times the corner frequency, in hertz.
    let pi_corner = warped.atan() * SPRING_REFERENCE_RATE;
    let there = (pi_corner / sample_rate.max(1.0)).tan();
    (1.0 - there) / (1.0 + there)
}

// `Wavelyne Spring`'s control indices, in panel order.
/// How many springs.
pub(super) const SPRINGS: usize = 0;
/// How tight they are.
pub(super) const TENSION: usize = 1;
/// How long they ring.
pub(super) const DECAY: usize = 2;
/// How much chirp.
pub(super) const DRIP: usize = 3;
/// How far the chirp sweeps.
pub(super) const DISPERSION: usize = 4;
/// How hard the transducer is driven.
pub(super) const DRIVE: usize = 5;
/// Where the tank rings.
pub(super) const RESONANCE: usize = 6;
/// Low cut.
pub(super) const LOW_CUT: usize = 7;
/// High cut.
pub(super) const HIGH_CUT: usize = 8;
/// Width.
pub(super) const WIDTH: usize = 9;
/// Dry/wet.
pub(super) const MIX: usize = 10;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// ⛔ **One modelled spring: dispersion, and a delay of its own.**
///
/// ▶ **The chirp is not an effect added to a spring — it IS the spring.** A wave
/// down a helical spring travels slower at low frequencies than high, so an
/// impulse comes back as a downward sweep. [`Dispersion`] is that mechanism;
/// the offset is how far down the tank this spring's transducer sits, which is
/// why three of them rattle rather than arriving together.
#[derive(Clone, Debug)]
struct Spring {
    /// The dispersive chain.
    chain: Dispersion,
    /// Its own delay, so the three springs do not arrive together.
    offset: DelayLine,
    /// How long that offset is, in samples.
    offset_samples: f64,
    /// ⚠ The offset's read weights, kept: the offset never moves, and solving them was thirty
    /// divides a spring a frame ([`DelayLine::read_kept`], TASK-655).
    kernel: LagrangeKernel,
    /// The rate it runs at — its poles are carried to it, see
    /// [`pole_at_rate`].
    sample_rate: f64,
}

impl Spring {
    /// A spring whose dispersion is `scale` times the base pole.
    fn new(scale: f64, offset_samples: f64, sample_rate: f64) -> Self {
        let rate_scale = sample_rate / 48_000.0;
        Self {
            chain: Dispersion::new(
                SPRING_STAGES,
                pole_at_rate((SPRING_POLE * scale).clamp(0.0, 0.95), sample_rate),
            ),
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            offset: DelayLine::new((4_096.0 * rate_scale.max(1.0)) as usize),
            offset_samples: offset_samples * rate_scale,
            kernel: LagrangeKernel::new(),
            sample_rate,
        }
    }

    /// Empty it.
    fn reset(&mut self) {
        self.chain.reset();
        self.offset.reset();
    }

    /// How steeply it disperses, from the Dispersion control.
    fn set_dispersion(&mut self, amount: f64, scale: f64) {
        self.chain.set_coefficient(pole_at_rate(
            (SPRING_POLE * scale * amount).clamp(0.0, 0.95),
            self.sample_rate,
        ));
    }

    /// One sample through the spring.
    #[cfg(test)]
    fn process(&mut self, input: f64) -> f64 {
        self.offset.write(input);
        self.chain
            .process(self.offset.read_kept(self.offset_samples, &mut self.kernel))
    }

    /// ⛔ **A piece through the spring** — [`Self::process`] a sample at a time, to the bit, its
    /// chain run over the piece a group of sections at a time ([`Dispersion::process_block`],
    /// TASK-655).
    fn process_block(&mut self, input: &[f64], out: &mut [f64]) {
        for (slot, x) in out.iter_mut().zip(input) {
            self.offset.write(*x);
            *slot = self.offset.read_kept(self.offset_samples, &mut self.kernel);
        }
        let frames = input.len().min(out.len());
        self.chain.process_block(&mut out[..frames]);
    }
}

/// `Wavelyne Spring` — the modelled spring tank.
pub(crate) struct SpringDevice {
    /// Its controls.
    params: Params,
    /// The tank behind the springs.
    tank: Fdn,
    /// ⛔ **Three springs, MONO — because a spring tank is one object.**
    ///
    /// ⚠ Not one set per channel: a real tank has three springs and two
    /// transducers, and the stereo comes from *where the pickups are*, not from
    /// two tanks. It is also half the arithmetic, and 120 all-pass sections
    /// times three is not free.
    springs: [Spring; MAX_SPRINGS],
    /// ⛔ **The transducer's nonlinearity — one, because the tank has one
    /// input.** ⚠ There used to be one per channel, and only the first was
    /// ever driven.
    transducer: Shaper,
    /// The front and back ends, per channel.
    channels: [ReverbChannel; CHANNELS],
    /// The tank's resonance, per channel.
    resonance: [Svf; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Width, smoothed.
    width: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl SpringDevice {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            tank: Fdn::new(48_000.0),
            springs: Self::build_springs(48_000.0),
            transducer: Shaper::new(Curve::Tanh),
            channels: [ReverbChannel::new(48_000.0), ReverbChannel::new(48_000.0)],
            resonance: [Svf::default(); CHANNELS],
            mix: Smoothed::glide(0.25),
            width: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⚠ Three springs at different poles and offsets, so their chirps do not
    /// land on top of each other. The scales are what a tank's three springs
    /// differing in gauge and length would do.
    fn build_springs(sample_rate: f64) -> [Spring; MAX_SPRINGS] {
        [
            Spring::new(1.0, 137.0, sample_rate),
            Spring::new(1.06, 211.0, sample_rate),
            Spring::new(0.94, 293.0, sample_rate),
        ]
    }

    /// ⛔ **Which springs each side picks up.**
    ///
    /// ⚠ Where a tank's stereo actually comes from: two pickups at different
    /// places along three springs. The middle spring reaches both, the outer
    /// two reach one each — so a mono tank comes out stereo without either side
    /// being a copy of the other.
    const PICKUPS: [[f64; MAX_SPRINGS]; CHANNELS] = [[1.0, 0.5, 0.0], [0.0, 0.5, 1.0]];
}

impl StockDevice for SpringDevice {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.tank = Fdn::new(sample_rate);
        self.springs = Self::build_springs(sample_rate);
        self.channels = [
            ReverbChannel::new(sample_rate),
            ReverbChannel::new(sample_rate),
        ];
        self.transducer = Shaper::new(Curve::Tanh);
        self.mix.prepare(sample_rate);
        self.width.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(spring::MIX) / 100.0);
        self.width.jump(self.params.get(spring::WIDTH) / 100.0);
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
        self.tank.reset();
        for spring in &mut self.springs {
            spring.reset();
        }
        self.transducer.reset();
        for channel in &mut self.channels {
            channel.reset();
        }
        for filter in &mut self.resonance {
            filter.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let count = self
            .params
            .index_at(spring::SPRINGS)
            .clamp(0, MAX_SPRINGS - 1)
            + 1;
        // ⛔⛔ **Tension moves the tank across its WHOLE travel.** It used to be
        // `(1.5 − t/2)` clamped at 1.2, which only came off the clamp past 0.6:
        // the bottom sixty per cent of the knob was one sound. A slack spring
        // carries its wave slower, so it is a longer tank; a tight one, shorter
        // — 1.92 at slack, 0.75 drawn tight, and 1.2 at the middle, where the
        // default sat before.
        let tension = self.params.get(spring::TENSION).clamp(0.0, 1.0);
        self.tank
            .set_size(1.2 * 1.6_f64.powf(2.0f64.mul_add(-tension, 1.0)));
        self.tank
            .set_decay(self.params.get(spring::DECAY), self.sample_rate);
        self.tank.set_damping(4_500.0, self.sample_rate);
        self.tank.set_low_decay(0.6, 250.0, self.sample_rate);

        let dispersion = self.params.get(spring::DISPERSION);
        for (index, spring) in self.springs.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let scale = [1.0, 1.06, 0.94][index];
            spring.set_dispersion(dispersion, scale);
        }

        let drip = self.params.get(spring::DRIP) / 100.0;
        let drive = level::from_db(self.params.get(spring::DRIVE));
        let recover = 1.0 / drive;
        let resonance_hz = self.params.get(spring::RESONANCE);
        for filter in &mut self.resonance {
            filter.set(Band::bell(resonance_hz, 2.5, 6.0), self.sample_rate);
        }
        let low_cut = self.params.get(spring::LOW_CUT);
        let high_cut = self.params.get(spring::HIGH_CUT);
        for channel in &mut self.channels {
            channel.set_diffusion(0.5);
            channel.set_tone(low_cut, high_cut, self.sample_rate);
        }

        self.mix.set(self.params.get(spring::MIX) / 100.0);
        self.width.set(self.params.get(spring::WIDTH) / 100.0);
        // ⚠ The pickups' level share, per block: it depends on the spring count
        // alone, and it was a `sqrt` per channel per sample.
        #[allow(clippy::cast_precision_loss)]
        let share = (count as f64).sqrt();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        // ⛔ **A piece at a time** (TASK-655): the transducer over the piece, then each spring's
        // chain over it ([`Dispersion::process_block`]), then the rest a sample at a time —
        // each part's state moves in the order it always did, so every sample is what it was.
        let mut start = 0;
        while start < frames {
            let take = (frames - start).min(PIECE);
            let mut driven = [0.0_f64; PIECE];
            for (slot, index) in driven.iter_mut().zip(start..start + take) {
                // ⛔ **The transducer is a real nonlinearity and it is FIRST.** A
                // spring tank is driven by a coil that saturates, which is why a
                // loud snare into a spring sounds different from a quiet one at the
                // same setting rather than just louder. ⚠ One transducer, because
                // the tank has one input.
                let struck = (left[index] + right[index]) * 0.5;
                *slot = self.transducer.process(struck * drive) * recover;
            }
            let mut pieces = [[0.0_f64; PIECE]; MAX_SPRINGS];
            for (piece, spring) in pieces.iter_mut().zip(self.springs.iter_mut()).take(count) {
                spring.process_block(&driven[..take], &mut piece[..take]);
            }
            for at in 0..take {
                let index = start + at;
                // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
                let mix = self.mix.advance();
                let width = self.width.advance();
                let dry = [left[index], right[index]];
                let driven = driven[at];
                let mut sprung = [0.0_f64; MAX_SPRINGS];
                for (slot, piece) in sprung.iter_mut().zip(&pieces).take(count) {
                    *slot = piece[at];
                }

                let mut wet = [0.0_f64; CHANNELS];
                for (channel, pickup) in Self::PICKUPS.iter().enumerate() {
                    let picked: f64 = sprung
                        .iter()
                        .zip(pickup)
                        .take(count)
                        .map(|(sample, weight)| sample * weight)
                        .sum();
                    let scaled = picked / share;
                    // ⚠ Drip blends the chirping path against the plain one, so the
                    // control has something to be at zero.
                    wet[channel] = self.channels[channel]
                        .feed_tank(drip.mul_add(scaled - driven, driven), 0.0);
                }
                let tank = self.tank.process(wet, 0.0, 0.0);
                let toned = [
                    self.channels[0].out_of_tank(self.resonance[0].process(tank[0])),
                    self.channels[1].out_of_tank(self.resonance[1].process(tank[1])),
                ];
                let spread = widen(toned, width);
                left[index] = mix.mul_add(spread[0] - dry[0], dry[0]);
                right[index] = mix.mul_add(spread[1] - dry[1], dry[1]);
            }
            start += take;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::reverb::test_util::reverb;
    use crate::registry;
    use crate::testing::{render, GATE_RATE};

    #[test]
    fn a_spring_chirps_the_same_in_seconds_at_every_rate() {
        // ⛔⛔ **CRD20 — the dispersion was counted in SAMPLES.** A cascade of
        // one-pole all-passes delays each frequency by a number of samples,
        // and the same 120 sections at the same pole were used at every rate:
        // at 96 kHz the spring's chirp was half as long as at 48, and at
        // 192 kHz a quarter. A spring is a length of wire; its chirp is a
        // time.
        let delay_ms = |rate: f64, freq_hz: f64| -> f64 {
            let spec = registry::find("spring").expect("in the roster");
            let mut spring = SpringDevice::new(spec);
            spring.prepare(rate, 512);
            spring.springs[0].set_dispersion(1.0, 1.0);
            spring.springs[0].chain.group_delay_samples(freq_hz, rate) / rate * 1_000.0
        };
        for freq_hz in [500.0, 1_000.0, 4_000.0] {
            let reference = delay_ms(48_000.0, freq_hz);
            for rate in [44_100.0, 96_000.0, 192_000.0] {
                let here = delay_ms(rate, freq_hz);
                assert!(
                    (here / reference - 1.0).abs() < 0.05,
                    "at {rate} Hz the spring delayed {freq_hz} Hz by {here:.2} ms, \
                     against {reference:.2} ms at 48 kHz"
                );
            }
        }
    }

    #[test]
    fn a_spring_chirps_and_the_chirp_goes_downwards() {
        // ⛔⛔ **THE MECHANISM, not an impression of one.** § 2 asks for chirp
        // group delay sweeping from about 40 ms at 500 Hz to 8 ms at 4 kHz. A
        // cascade of all-pass stages delays the low end more than the top, so
        // an impulse comes out as a downward sweep — which is what a spring
        // does and why it drips.
        //
        // ⚠ Measured as the centre of energy of the impulse response inside two
        // bands, which is group delay by another name and does not need a
        // derivative of a noisy phase curve.
        let mut spring = Spring::new(1.0, 0.0, GATE_RATE);
        spring.set_dispersion(1.0, 1.0);
        let frames = 1 << 14;
        let response: Vec<f64> = (0..frames)
            .map(|n| spring.process(if n == 0 { 1.0 } else { 0.0 }))
            .collect();

        let centre_of_energy = |low: f64, high: f64| -> f64 {
            let q = core::f64::consts::FRAC_1_SQRT_2;
            let mut pass = Svf::new(Band::high_pass(low, q), GATE_RATE);
            let mut stop = Svf::new(Band::low_pass(high, q), GATE_RATE);
            let mut weighted = 0.0;
            let mut total = 0.0;
            for (index, sample) in response.iter().enumerate() {
                let banded = stop.process(pass.process(*sample));
                let energy = banded * banded;
                #[allow(clippy::cast_precision_loss)]
                {
                    weighted += energy * index as f64;
                }
                total += energy;
            }
            if total <= 0.0 {
                return 0.0;
            }
            weighted / total / GATE_RATE * 1_000.0
        };

        let low = centre_of_energy(350.0, 700.0);
        let high = centre_of_energy(3_000.0, 6_000.0);
        assert!(
            low > high * 1.5,
            "the low band arrived at {low:.1} ms and the high at {high:.1} ms — that is not a chirp"
        );
    }

    /// ⛔ TASK-655: **the tank run a piece at a time is the tank run a frame at a time, to the
    /// bit.** A block of one frame is the old order exactly (the transducer, each spring, the
    /// rest, then the next frame), so every longer block, across the piece's edges and short of
    /// them, must give the same bits: three springs, all drip, the transducer driven, the
    /// channels apart.
    #[test]
    fn a_tank_in_pieces_is_the_tank_a_frame_at_a_time_to_the_bit() {
        let mut noise = crate::rng::stream(11, "test/spring/pieces");
        let left: Vec<f64> = (0..6_000).map(|_| noise.bipolar() * 0.5).collect();
        let right: Vec<f64> = (0..6_000).map(|_| noise.bipolar() * 0.5).collect();
        let run = |block: usize| {
            let mut spring = reverb("spring");
            #[allow(clippy::cast_precision_loss)]
            spring.set_param(spring::SPRINGS, (MAX_SPRINGS - 1) as f64);
            spring.set_param(spring::DRIP, 100.0);
            spring.set_param(spring::DRIVE, 12.0);
            spring.set_param(spring::MIX, 100.0);
            crate::testing::render_stereo(spring.as_mut(), &left, &right, block)
        };
        let (want_left, want_right) = run(1);
        for block in [7, 64, 65, 128, 500] {
            let (got_left, got_right) = run(block);
            for (n, (g, w)) in got_left
                .iter()
                .zip(&want_left)
                .chain(got_right.iter().zip(&want_right))
                .enumerate()
            {
                assert_eq!(g.to_bits(), w.to_bits(), "blocks of {block}, sample {n}");
            }
        }
    }

    #[test]
    fn every_setting_of_the_springs_tension_is_a_different_tank() {
        // ⛔ **Wavelyne Spring's Tension did nothing below 0.6**: the tank size it gave
        // was clamped at 1.2 until the knob was past the middle, so the
        // bottom sixty per cent of its travel was one sound.
        let run = |tension: f64| -> Vec<f64> {
            let mut spring = reverb("spring");
            spring.set_param(spring::TENSION, tension);
            spring.set_param(spring::MIX, 100.0);
            let mut input = vec![0.0_f64; 24_000];
            input[1_000] = 1.0;
            render(spring.as_mut(), &input, 480)
        };
        let slack = run(0.0);
        let middle = run(0.3);
        let apart = slack
            .iter()
            .zip(&middle)
            .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
        assert!(
            apart > 1e-4,
            "tension 0 and 0.3 made the same tank ({apart:e})"
        );
    }
}
