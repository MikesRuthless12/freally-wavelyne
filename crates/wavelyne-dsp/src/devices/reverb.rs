//! `Chamber`, `Foil` and `Coil` — the three reverbs.
//!
//! ⛔ **One tank, three instruments.** All three sit on [`crate::fdn::Fdn`], so
//! "two seconds" means the same two seconds in each — see that module for why
//! that matters and why the matrix has to be orthogonal. What makes them
//! different is what happens in front of the tank and what is done to its
//! output:
//!
//! | | in front | in the loop | after |
//! |---|---|---|---|
//! | `Chamber` | four diffusion all-passes, pre-delay | damping, low-decay tilt | width, tone |
//! | `Foil` | dense all-passes at plate spacings | short lines, bright damping | driver/pickup spread |
//! | `Coil` | a saturating transducer | long dispersive all-pass chains | tank resonance |
//!
//! ## ⚠ The honest limit, per § 5 — and it is the same one three times
//!
//! § 2 asks for `Foil` to be **several thousand tuned resonators from the
//! dispersive thin-plate equation** and for `Coil` to be **three tanks of about
//! 120 dispersive all-pass stages each**. What is built is a feedback delay
//! network shaped to behave like each: `Foil` with short, dense, bright lines
//! and no low-decay tilt, `Coil` with a real dispersive all-pass chain in front
//! of it and a saturating transducer.
//!
//! ⛔ **So `Coil` chirps and `Foil` does not build up like a room**, which are
//! the two things a producer reaches for them for — but neither is a solution of
//! the physical equation, and `Foil`'s mode spacing is not claimed to follow the
//! plate law. Said here rather than left for somebody to measure.
//!
//! ⚠ **`Coil`'s dispersion IS real** and is gated: a cascade of all-pass stages
//! has group delay that falls with frequency, which is the chirp that makes a
//! spring drip. That part is not an impression of a spring; it is the mechanism.

use crate::delay::{AllPass, DelayLine};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::fdn::Fdn;
use crate::filter::{Band, Dispersion, Svf};
use crate::level;
use crate::shaper::{Curve, Shaper};

/// How many input diffusion all-passes each reverb runs.
const DIFFUSERS: usize = 4;

/// ⛔ **The diffusers' delays, in samples at 48 kHz.**
///
/// ⚠ Mutually prime and short — 5 to 12 ms. Their job is to turn a click into a
/// burst before it reaches the tank, so the first thing a listener hears is not
/// sixteen discrete taps.
const DIFFUSER_SAMPLES: [f64; DIFFUSERS] = [241.0, 373.0, 521.0, 683.0];

/// ⛔⛔ **The most pre-delay any of them can hold, in SECONDS — CRD20.**
///
/// ▶ It used to be 32 768 samples at every rate: 680 ms at 48 kHz, but 170 ms
/// at 192 kHz against a control that offers 250 — the top of its travel was
/// silently clipped. Sized from the rate at `prepare` now, a little past the
/// longest control, so moving the control cannot allocate.
pub(super) const MAX_PREDELAY_S: f64 = 0.3;

/// The pre-delay line's length at `sample_rate`, in samples.
pub(super) fn predelay_capacity(sample_rate: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (MAX_PREDELAY_S * sample_rate).ceil() as usize + 8;
    samples
}

/// ⛔ **How many dispersive all-pass stages one of `Coil`'s springs has.**
///
/// ⚠ § 2 asks for "roughly 120", and 120 is what it takes: at the coefficient
/// below the chain gives about **38 ms of group delay at 500 Hz falling to
/// 7.6 ms at 4 kHz**, against the specification's 40 ms and 8 ms. The stage
/// count is the absolute delay and the coefficient is the *slope*; they are two
/// controls over one curve, which is why both are constants with the numbers
/// written down.
const SPRING_STAGES: usize = 120;

/// How many springs `Coil` can run.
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

/// ⛔ **Everything a reverb needs one of PER CHANNEL** that is not the tank.
///
/// ⚠ The tank itself is stereo in and stereo out — see [`Fdn::process`] — so it
/// is not in here.
#[derive(Clone, Debug)]
struct ReverbChannel {
    /// The input diffusers.
    diffusers: [AllPass; DIFFUSERS],
    /// The pre-delay.
    predelay: DelayLine,
    /// Low cut and high cut on the wet path.
    tone: [Svf; 2],
}

impl ReverbChannel {
    /// A channel sized for the rate.
    fn new(sample_rate: f64) -> Self {
        let scale = sample_rate / 48_000.0;
        // ⚠ `AllPass` owns a delay line, so it is not `Copy` and `[expr; N]`
        // will not build an array of them. Built by index instead.
        let diffusers =
            core::array::from_fn(|index| AllPass::new(DIFFUSER_SAMPLES[index] * scale, 0.7));
        Self {
            diffusers,
            predelay: DelayLine::new(predelay_capacity(sample_rate)),
            tone: [Svf::default(); 2],
        }
    }

    /// Empty everything.
    fn reset(&mut self) {
        for stage in &mut self.diffusers {
            stage.reset();
        }
        self.predelay.reset();
        for filter in &mut self.tone {
            filter.reset();
        }
    }

    /// How much each diffuser holds back.
    fn set_diffusion(&mut self, amount: f64) {
        for stage in &mut self.diffusers {
            stage.set_gain(amount.clamp(0.0, 0.85));
        }
    }

    /// The tone filters on the wet path.
    fn set_tone(&mut self, low_cut: f64, high_cut: f64, sample_rate: f64) {
        let q = core::f64::consts::FRAC_1_SQRT_2;
        self.tone[0].set(Band::high_pass(low_cut, q), sample_rate);
        self.tone[1].set(Band::low_pass(high_cut, q), sample_rate);
    }

    /// One sample on its way into the tank: pre-delayed, then diffused.
    fn feed_tank(&mut self, input: f64, predelay_samples: f64) -> f64 {
        self.predelay.write(input);
        let mut signal = self.predelay.read(predelay_samples.max(0.0));
        for stage in &mut self.diffusers {
            signal = stage.process(signal);
        }
        signal
    }

    /// One sample out of the tank, through the tone controls.
    fn out_of_tank(&mut self, input: f64) -> f64 {
        let mut signal = input;
        for filter in &mut self.tone {
            signal = filter.process(signal);
        }
        signal
    }
}

/// ⛔ **The width matrix every reverb here shares.**
///
/// ⚠ At 0 % the two taps are summed, at 100 % they are as the tank made them,
/// and past that the side is lifted. One function so every reverb panel —
/// these three and `Vault` — agrees about what "width" is.
pub(super) fn widen(pair: [f64; 2], width: f64) -> [f64; 2] {
    let mid = (pair[0] + pair[1]) * 0.5;
    let side = (pair[0] - pair[1]) * 0.5 * width;
    [mid + side, mid - side]
}

// ─────────────────────────────────────────────────────────────────────────────
// Chamber
// ─────────────────────────────────────────────────────────────────────────────

/// `Chamber`'s control indices, in panel order.
mod chamber {
    /// How big the space is.
    pub(super) const SIZE: usize = 0;
    /// How long the tail is.
    pub(super) const DECAY: usize = 1;
    /// The gap before the tail starts.
    pub(super) const PREDELAY: usize = 2;
    /// How smeared the input is.
    pub(super) const DIFFUSION: usize = 3;
    /// Where the tail's top starts coming off.
    pub(super) const DAMPING: usize = 4;
    /// How much longer the bass rings than the rest.
    pub(super) const LOW_DECAY: usize = 5;
    /// How much the lines wander.
    pub(super) const MODULATION: usize = 6;
    /// How wide the two taps are.
    pub(super) const WIDTH: usize = 7;
    /// Low cut on the wet path.
    pub(super) const LOW_CUT: usize = 8;
    /// High cut on the wet path.
    pub(super) const HIGH_CUT: usize = 9;
    /// Hold the tail.
    pub(super) const FREEZE: usize = 10;
    /// Dry/wet.
    pub(super) const MIX: usize = 11;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// `Chamber` — the algorithmic room and hall.
pub(crate) struct Chamber {
    /// Its controls.
    params: Params,
    /// The tank.
    tank: Fdn,
    /// The front and back ends, per channel.
    channels: [ReverbChannel; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Width, smoothed.
    width: Smoothed,
    /// Where the slow modulation has got to, in cycles.
    phase: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Chamber {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            tank: Fdn::new(48_000.0),
            channels: [ReverbChannel::new(48_000.0), ReverbChannel::new(48_000.0)],
            mix: Smoothed::glide(0.25),
            width: Smoothed::glide(1.0),
            phase: 0.0,
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Chamber {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.tank = Fdn::new(sample_rate);
        self.channels = [
            ReverbChannel::new(sample_rate),
            ReverbChannel::new(sample_rate),
        ];
        self.mix.prepare(sample_rate);
        self.width.prepare(sample_rate);
        self.settle();
        self.phase = 0.0;
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(chamber::MIX) / 100.0);
        self.width.jump(self.params.get(chamber::WIDTH) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **A pre-delay is not latency.** It is the gap a producer asked for
        // between the sound and its reflection, and compensating it would move
        // every other track back to remove exactly the thing that was set. The
        // wet path is late on purpose; the dry path is not late at all.
        0
    }

    fn reset(&mut self) {
        self.tank.reset();
        for channel in &mut self.channels {
            channel.reset();
        }
        self.phase = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let size = self.params.get(chamber::SIZE) / 20.0;
        self.tank.set_size(size);
        self.tank
            .set_decay(self.params.get(chamber::DECAY), self.sample_rate);
        self.tank.set_damping(
            self.params.get(chamber::DAMPING) * 1_000.0,
            self.sample_rate,
        );
        self.tank
            .set_low_decay(self.params.get(chamber::LOW_DECAY), 250.0, self.sample_rate);
        self.tank.set_frozen(self.params.on(chamber::FREEZE));

        let diffusion = self.params.get(chamber::DIFFUSION) / 100.0 * 0.85;
        let low_cut = self.params.get(chamber::LOW_CUT);
        let high_cut = self.params.get(chamber::HIGH_CUT);
        for channel in &mut self.channels {
            channel.set_diffusion(diffusion);
            channel.set_tone(low_cut, high_cut, self.sample_rate);
        }

        let predelay = self.params.get(chamber::PREDELAY) / 1_000.0 * self.sample_rate;
        // ⚠ Up to two samples of wander. More is a chorus on the tail, which is
        // a different device; less does not stop a long tail ringing.
        let modulation = self.params.get(chamber::MODULATION) / 100.0 * 2.0;
        let step = 0.7 / self.sample_rate;

        self.mix.set(self.params.get(chamber::MIX) / 100.0);
        self.width.set(self.params.get(chamber::WIDTH) / 100.0);

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let width = self.width.advance();
            let dry = [left[index], right[index]];
            let into = [
                self.channels[0].feed_tank(dry[0], predelay),
                self.channels[1].feed_tank(dry[1], predelay),
            ];
            let out = self.tank.process(into, modulation, self.phase);
            self.phase = (self.phase + step).fract();
            let toned = [
                self.channels[0].out_of_tank(out[0]),
                self.channels[1].out_of_tank(out[1]),
            ];
            let wet = widen(toned, width);
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Foil
// ─────────────────────────────────────────────────────────────────────────────

/// `Foil`'s control indices, in panel order.
mod foil {
    /// How tight the sheet is — its brightness and mode spacing.
    pub(super) const TENSION: usize = 0;
    /// How big the sheet is.
    pub(super) const SIZE: usize = 1;
    /// How long it rings.
    pub(super) const DECAY: usize = 2;
    /// Where the top comes off.
    pub(super) const DAMPING: usize = 3;
    /// The gap before it starts.
    pub(super) const PREDELAY: usize = 4;
    /// Where on the sheet it is struck.
    pub(super) const DRIVER: usize = 5;
    /// How far apart the pickups are.
    pub(super) const PICKUP_SPREAD: usize = 6;
    /// How much the sheet wanders.
    pub(super) const MODULATION: usize = 7;
    /// Low cut.
    pub(super) const LOW_CUT: usize = 8;
    /// High cut.
    pub(super) const HIGH_CUT: usize = 9;
    /// Dry/wet.
    pub(super) const MIX: usize = 10;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// `Foil` — the modelled plate.
///
/// ⚠ **A plate is not a room, and the difference is in the front end.** There
/// is no build-up: a plate is dense from the first millisecond, which is why the
/// diffusers run near their limit and the tank is short and bright.
pub(crate) struct Foil {
    /// Its controls.
    params: Params,
    /// The tank.
    tank: Fdn,
    /// The front and back ends, per channel.
    channels: [ReverbChannel; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Where the modulation has got to.
    phase: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Foil {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            tank: Fdn::new(48_000.0),
            channels: [ReverbChannel::new(48_000.0), ReverbChannel::new(48_000.0)],
            mix: Smoothed::glide(0.25),
            phase: 0.0,
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Foil {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.tank = Fdn::new(sample_rate);
        self.channels = [
            ReverbChannel::new(sample_rate),
            ReverbChannel::new(sample_rate),
        ];
        self.mix.prepare(sample_rate);
        self.settle();
        self.phase = 0.0;
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(foil::MIX) / 100.0);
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
        for channel in &mut self.channels {
            channel.reset();
        }
        self.phase = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        // ⚠ **A plate is small.** Even at its largest the lines are a fraction
        // of a hall's, which is what stops it sounding like a room.
        let tension = self.params.get(foil::TENSION);
        let size = self.params.get(foil::SIZE) / 8.0 * (1.4 - tension * 0.4);
        self.tank.set_size(size.clamp(0.25, 1.2));
        self.tank
            .set_decay(self.params.get(foil::DECAY), self.sample_rate);
        self.tank
            .set_damping(self.params.get(foil::DAMPING) * 1_000.0, self.sample_rate);
        // ⛔ **No low-decay tilt.** A plate's bass does NOT ring longer than its
        // top — that is a room's behaviour, and it is the single thing that
        // makes a plate emulation sound like a small hall instead.
        self.tank.set_low_decay(1.0, 250.0, self.sample_rate);

        // ⚠ Near the limit: a plate has no build-up to hear.
        let low_cut = self.params.get(foil::LOW_CUT);
        let high_cut = self.params.get(foil::HIGH_CUT);
        for channel in &mut self.channels {
            channel.set_diffusion(0.78);
            channel.set_tone(low_cut, high_cut, self.sample_rate);
        }

        let predelay = self.params.get(foil::PREDELAY) / 1_000.0 * self.sample_rate;
        let modulation = self.params.get(foil::MODULATION) / 100.0 * 1.5;
        let step = 1.1 / self.sample_rate;
        // ⛔ **Where it is struck decides how much of the input each side gets.**
        // ⚠ A driver off-centre feeds the two pickups unequally, which is where
        // a plate's stereo comes from — it has no two channels of its own.
        let driver = self.params.get(foil::DRIVER);
        let spread = self.params.get(foil::PICKUP_SPREAD) / 100.0;

        self.mix.set(self.params.get(foil::MIX) / 100.0);

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let dry = [left[index], right[index]];
            let struck = (dry[0] + dry[1]) * 0.5;
            let into = [
                self.channels[0].feed_tank(struck * (1.0 - driver * 0.5), predelay),
                self.channels[1].feed_tank(struck * (1.0 + driver * 0.5), predelay),
            ];
            let out = self.tank.process(into, modulation, self.phase);
            self.phase = (self.phase + step).fract();
            let toned = [
                self.channels[0].out_of_tank(out[0]),
                self.channels[1].out_of_tank(out[1]),
            ];
            let wet = widen(toned, spread * 2.0);
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Coil
// ─────────────────────────────────────────────────────────────────────────────

/// `Coil`'s control indices, in panel order.
mod coil {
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
}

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
    fn process(&mut self, input: f64) -> f64 {
        self.offset.write(input);
        self.chain.process(self.offset.read(self.offset_samples))
    }
}

/// `Coil` — the modelled spring tank.
pub(crate) struct Coil {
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

impl Coil {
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

impl StockDevice for Coil {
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
        self.mix.jump(self.params.get(coil::MIX) / 100.0);
        self.width.jump(self.params.get(coil::WIDTH) / 100.0);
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
            .index_at(coil::SPRINGS)
            .clamp(0, MAX_SPRINGS - 1)
            + 1;
        // ⛔⛔ **Tension moves the tank across its WHOLE travel.** It used to be
        // `(1.5 − t/2)` clamped at 1.2, which only came off the clamp past 0.6:
        // the bottom sixty per cent of the knob was one sound. A slack spring
        // carries its wave slower, so it is a longer tank; a tight one, shorter
        // — 1.92 at slack, 0.75 drawn tight, and 1.2 at the middle, where the
        // default sat before.
        let tension = self.params.get(coil::TENSION).clamp(0.0, 1.0);
        self.tank
            .set_size(1.2 * 1.6_f64.powf(2.0f64.mul_add(-tension, 1.0)));
        self.tank
            .set_decay(self.params.get(coil::DECAY), self.sample_rate);
        self.tank.set_damping(4_500.0, self.sample_rate);
        self.tank.set_low_decay(0.6, 250.0, self.sample_rate);

        let dispersion = self.params.get(coil::DISPERSION);
        for (index, spring) in self.springs.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let scale = [1.0, 1.06, 0.94][index];
            spring.set_dispersion(dispersion, scale);
        }

        let drip = self.params.get(coil::DRIP) / 100.0;
        let drive = level::from_db(self.params.get(coil::DRIVE));
        let recover = 1.0 / drive;
        let resonance_hz = self.params.get(coil::RESONANCE);
        for filter in &mut self.resonance {
            filter.set(Band::bell(resonance_hz, 2.5, 6.0), self.sample_rate);
        }
        let low_cut = self.params.get(coil::LOW_CUT);
        let high_cut = self.params.get(coil::HIGH_CUT);
        for channel in &mut self.channels {
            channel.set_diffusion(0.5);
            channel.set_tone(low_cut, high_cut, self.sample_rate);
        }

        self.mix.set(self.params.get(coil::MIX) / 100.0);
        self.width.set(self.params.get(coil::WIDTH) / 100.0);
        // ⚠ The pickups' level share, per block: it depends on the spring count
        // alone, and it was a `sqrt` per channel per sample.
        #[allow(clippy::cast_precision_loss)]
        let share = (count as f64).sqrt();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let width = self.width.advance();
            let dry = [left[index], right[index]];
            // ⛔ **The transducer is a real nonlinearity and it is FIRST.** A
            // spring tank is driven by a coil that saturates, which is why a
            // loud snare into a spring sounds different from a quiet one at the
            // same setting rather than just louder. ⚠ One transducer, because
            // the tank has one input.
            let struck = (dry[0] + dry[1]) * 0.5;
            let driven = self.transducer.process(struck * drive) * recover;

            let mut sprung = [0.0_f64; MAX_SPRINGS];
            for (index, spring) in self.springs.iter_mut().take(count).enumerate() {
                sprung[index] = spring.process(driven);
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
                wet[channel] =
                    self.channels[channel].feed_tank(drip.mul_add(scaled - driven, driven), 0.0);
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{render, silence_in_silence_out, GATE_RATE};

    /// One of the three, prepared at the gate rate.
    fn reverb(type_id: &str) -> Box<dyn StockDevice> {
        registry::build(type_id, GATE_RATE, 512).expect("built")
    }

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        let chamber = registry::find("chamber").expect("in the roster");
        assert_eq!(chamber.params.len(), chamber::COUNT);
        assert_eq!(chamber.params[chamber::DECAY].id, "decay");
        assert_eq!(chamber.params[chamber::FREEZE].id, "freeze");
        assert_eq!(chamber.params[chamber::MIX].id, "mix");

        let foil = registry::find("foil").expect("in the roster");
        assert_eq!(foil.params.len(), foil::COUNT);
        assert_eq!(foil.params[foil::TENSION].id, "tension");
        assert_eq!(foil.params[foil::PICKUP_SPREAD].id, "pickup_spread");

        let coil = registry::find("coil").expect("in the roster");
        assert_eq!(coil.params.len(), coil::COUNT);
        assert_eq!(coil.params[coil::SPRINGS].id, "springs");
        assert_eq!(coil.params[coil::DRIP].id, "drip");
    }

    #[test]
    fn every_reverb_makes_a_tail_and_it_outlasts_the_sound() {
        // ⚠ The claim that makes it a reverb at all: something is still there
        // long after the input stopped.
        for type_id in ["chamber", "foil", "coil"] {
            let mut device = reverb(type_id);
            let mut input = vec![0.0_f64; 48_000];
            for (index, slot) in input.iter_mut().take(480).enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 700.0 * index as f64 / GATE_RATE;
                *slot = 0.5 * phase.sin();
            }
            let output = render(device.as_mut(), &input, 128);
            let late = output[24_000..]
                .iter()
                .fold(0.0_f64, |worst, sample| worst.max(sample.abs()));
            assert!(
                late > 1e-4,
                "{type_id} had nothing left half a second after the sound stopped: {late}"
            );
        }
    }

    #[test]
    fn a_spring_chirps_the_same_in_seconds_at_every_rate() {
        // ⛔⛔ **CRD20 — the dispersion was counted in SAMPLES.** A cascade of
        // one-pole all-passes delays each frequency by a number of samples,
        // and the same 120 sections at the same pole were used at every rate:
        // at 96 kHz the spring's chirp was half as long as at 48, and at
        // 192 kHz a quarter. A spring is a length of wire; its chirp is a
        // time.
        let delay_ms = |rate: f64, freq_hz: f64| -> f64 {
            let spec = registry::find("coil").expect("in the roster");
            let mut coil = Coil::new(spec);
            coil.prepare(rate, 512);
            coil.springs[0].set_dispersion(1.0, 1.0);
            coil.springs[0].chain.group_delay_samples(freq_hz, rate) / rate * 1_000.0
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

    #[test]
    fn a_plates_bass_does_not_outlast_its_top() {
        // ⛔ **The one thing that separates a plate from a small hall**, and the
        // reason `Foil` sets its low-decay tilt to unity rather than leaving
        // `Chamber`'s. A plate that rings longer in the bass sounds like a room,
        // which is the emulation everybody has heard and nobody wants.
        let mut device = reverb("foil");
        device.set_param(foil::DECAY, 3.0);
        device.set_param(foil::MIX, 100.0);

        let tail_at = |device: &mut dyn StockDevice, hz: f64| -> f64 {
            let frames = 48_000;
            let mut input = vec![0.0_f64; frames];
            for (index, slot) in input.iter_mut().take(2_400).enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * hz * index as f64 / GATE_RATE;
                *slot = 0.5 * phase.sin();
            }
            let output = render(device, &input, 128);
            output[24_000..]
                .iter()
                .map(|sample| sample * sample)
                .sum::<f64>()
                .sqrt()
        };

        let bass = tail_at(device.as_mut(), 120.0);
        let mut fresh = reverb("foil");
        fresh.set_param(foil::DECAY, 3.0);
        fresh.set_param(foil::MIX, 100.0);
        let top = tail_at(fresh.as_mut(), 2_000.0);
        assert!(
            bass < top * 4.0,
            "the bass tail was {bass:.5} against a top of {top:.5}"
        );
    }

    #[test]
    fn no_reverb_makes_a_sound_out_of_silence() {
        for type_id in ["chamber", "foil", "coil"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    #[test]
    fn every_reverb_declares_no_latency() {
        // ⛔ **A pre-delay is not latency** — see `Chamber::latency_samples`.
        for type_id in ["chamber", "foil", "coil"] {
            assert_eq!(reverb(type_id).latency_samples(), 0, "{type_id}");
        }
    }

    /// ⛔ **Energy per second of `device`'s answer to a 100 Hz burst**, for
    /// six seconds.
    fn bass_tail(device: &mut dyn StockDevice) -> Vec<f64> {
        let second = GATE_RATE as usize;
        let mut input = vec![0.0_f64; second * 6];
        for (index, slot) in input.iter_mut().take(2_400).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 100.0 * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        let output = render(device, &input, 480);
        output
            .chunks(second)
            .map(|chunk| chunk.iter().map(|s| s * s).sum::<f64>())
            .collect()
    }

    #[test]
    fn chamber_at_its_defaults_lets_a_bass_note_die_away() {
        // ⛔⛔ **CRD2, END TO END.** At its own defaults — Low Decay 1.2 —
        // `Chamber` fed a bass note back louder on every pass round the tank
        // and ran it to infinity. Nobody had to touch a control.
        let mut chamber = reverb("chamber");
        chamber.set_param(chamber::MIX, 100.0);
        let sums = bass_tail(chamber.as_mut());
        assert!(sums.iter().all(|sum| sum.is_finite()), "{sums:?}");
        for pair in sums.windows(2) {
            assert!(pair[1] < pair[0], "the tail grew: {sums:?}");
        }
    }

    #[test]
    fn where_the_plate_is_struck_decides_which_side_hears_it_first() {
        // ⛔ **CRD15 — Driver Position did nothing**, because the tank's two
        // outputs were the sum and difference of the same two lines: both
        // sides heard both inputs identically, however unequally they were
        // fed. With every line tapped, a driver off to one side is a plate
        // that answers from that side first.
        let balance = |driver: f64| -> f64 {
            let mut foil = reverb("foil");
            foil.set_param(foil::DRIVER, driver);
            foil.set_param(foil::MIX, 100.0);
            foil.set_param(foil::PREDELAY, 0.0);
            let mut input = vec![0.0_f64; 20_000];
            input[10_000] = 1.0;
            let (left, right) = crate::testing::render_stereo(foil.as_mut(), &input, &input, 480);
            let energy = |lane: &[f64]| lane[10_000..14_800].iter().map(|s| s * s).sum::<f64>();
            level::power_to_db(energy(&left) / energy(&right))
        };
        let struck_left = balance(-1.0);
        let struck_right = balance(1.0);
        assert!(
            (struck_left - struck_right).abs() > 3.0,
            "moving the driver end to end moved the early balance from {struck_left:.2} to {struck_right:.2} dB"
        );
    }

    #[test]
    fn every_setting_of_the_springs_tension_is_a_different_tank() {
        // ⛔ **Coil's Tension did nothing below 0.6**: the tank size it gave
        // was clamped at 1.2 until the knob was past the middle, so the
        // bottom sixty per cent of its travel was one sound.
        let run = |tension: f64| -> Vec<f64> {
            let mut coil = reverb("coil");
            coil.set_param(coil::TENSION, tension);
            coil.set_param(coil::MIX, 100.0);
            let mut input = vec![0.0_f64; 24_000];
            input[1_000] = 1.0;
            render(coil.as_mut(), &input, 480)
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

    /// ⛔ When a reverb's answer to an impulse first arrives, in seconds after
    /// it, at `rate`.
    fn first_arrival_s(type_id: &str, rate: f64, settings: &[(usize, f64)]) -> f64 {
        let mut device = registry::build(type_id, rate, 512).expect("built");
        for (index, value) in settings {
            device.set_param(*index, *value);
        }
        let context = crate::device::Context {
            sample_rate: rate,
            rolling: true,
            ..crate::device::Context::default()
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (impulse_at, frames) = ((rate * 0.25) as usize, (rate * 0.9) as usize);
        let block = 512;
        let mut scratch = vec![0.0_f64; block * CHANNELS];
        let mut at = 0;
        while at < frames {
            scratch.fill(0.0);
            if (at..at + block).contains(&impulse_at) {
                scratch[impulse_at - at] = 1.0;
                scratch[block + impulse_at - at] = 1.0;
            }
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..], &mut rest[..]],
                    notes: &[],
                    context,
                };
                device.process(&mut frame);
            }
            if at > impulse_at {
                if let Some(offset) = scratch[..block].iter().position(|s| s.abs() > 1e-6) {
                    #[allow(clippy::cast_precision_loss)]
                    return (at + offset - impulse_at) as f64 / rate;
                }
            }
            at += block;
        }
        f64::INFINITY
    }

    #[test]
    fn a_long_pre_delay_is_a_long_pre_delay_at_every_rate() {
        // ⛔ **CRD20 — the pre-delay line was 32 768 samples at every rate.**
        // That is 680 ms at 48 kHz and 170 ms at 192 kHz, where the control
        // still offers 250: the top of its travel was silently clipped.
        for rate in [48_000.0, 192_000.0] {
            let short = first_arrival_s(
                "chamber",
                rate,
                &[(chamber::MIX, 100.0), (chamber::PREDELAY, 50.0)],
            );
            let long = first_arrival_s(
                "chamber",
                rate,
                &[(chamber::MIX, 100.0), (chamber::PREDELAY, 250.0)],
            );
            assert!(
                ((long - short) - 0.2).abs() < 0.002,
                "at {rate} Hz, 200 ms more pre-delay moved the first arrival by {:.1} ms",
                (long - short) * 1_000.0
            );
        }
    }
}
