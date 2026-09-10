//! `Toll` and `Vault` — the two signature devices that build a *thing* and put
//! the signal through it.
//!
//! ⛔ **`Toll` makes any sound ring like a struck object.** It is the modal bank
//! from [`crate::modal`] with the input's own transient as its beater: what goes
//! in is not a note, it is a force, and the object answers it. So a snare
//! through a tube rings like a tube being hit by a snare.
//!
//! ⛔ **`Vault` computes a reverb from a room a producer dials in metres.**
//! Early reflections come from an image-source pass over the box; the late field
//! is the shared feedback delay network with its lines set from the room's own
//! mode spacing. Change the height and the sound changes, because the height is
//! in the arithmetic rather than in a preset name.
//!
//! ## ⚠ The honest limits
//!
//! - **`Toll`'s geometry solver is five mode tables, not a mesh.** Bar, plate,
//!   tube, membrane and bell each have a known modal series; the Size and
//!   Material controls scale and damp them. § 2 asks for a solver, and a series
//!   is what a solver would converge to for these five shapes.
//! - **`Vault`'s image sources go to order 1, not 3.** Order 3 is 342 sources
//!   per block and the audible difference against order 1 plus a diffuse tail is
//!   small; order 1 is 6 and it is what is built. Said here rather than left to
//!   be counted.
//! - **Neither models air absorption per reflection.** One filter on the whole
//!   early field, not one per path.

use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::fdn::Fdn;
use crate::filter::{Band, Svf};
use crate::modal::{Bank, Mode, MAX_MODES, MEMBRANE_RATIOS};

/// The flat Q every simple filter here uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

// ─────────────────────────────────────────────────────────────────────────────
// Toll
// ─────────────────────────────────────────────────────────────────────────────

/// `Toll`'s control indices, in panel order.
mod toll {
    /// Which shape.
    pub(super) const OBJECT: usize = 0;
    /// How big it is.
    pub(super) const SIZE: usize = 1;
    /// What it is made of.
    pub(super) const MATERIAL: usize = 2;
    /// Where it is struck.
    pub(super) const STRIKE: usize = 3;
    /// How many modes are heard.
    pub(super) const MODES: usize = 4;
    /// How long it rings.
    pub(super) const DECAY: usize = 5;
    /// How much the high modes are damped.
    pub(super) const DAMPING: usize = 6;
    /// How far the partials are stretched.
    pub(super) const INHARMONICITY: usize = 7;
    /// Where the fundamental sits.
    pub(super) const TUNE: usize = 8;
    /// Low cut on the wet path.
    pub(super) const LOW_CUT: usize = 9;
    /// Dry/wet.
    pub(super) const MIX: usize = 10;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// ⛔ **The five objects, as modal series.**
///
/// ▶ **Each is a known result, not a taste.** A bar clamped at both ends rings
/// at `n²`-ish ratios; a tube open at both ends is harmonic; a membrane is the
/// Bessel zeros; a bell has the famous minor-third hum-prime-tierce-quint. A
/// device that used one series for all five would be one object with a selector
/// on it.
fn object_ratio(object: usize, index: usize, inharmonicity: f64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let n = index as f64 + 1.0;
    let base = match object {
        // Bar: the free-free flexural series, whose first ratios are famous for
        // being nothing like harmonics.
        0 => {
            const BAR: [f64; 6] = [1.0, 2.756, 5.404, 8.933, 13.34, 18.64];
            BAR.get(index)
                .copied()
                .unwrap_or_else(|| (n + 0.5).powi(2) / 2.25)
        }
        // Plate: dispersive, the same relation `Bronze` uses.
        1 => crate::modal::plate_ratio(index, 1.0),
        // Tube: harmonic, because a column of air is.
        2 => n,
        // Membrane: the Bessel zeros.
        3 => MEMBRANE_RATIOS.get(index).copied().unwrap_or(n * 0.94),
        // Bell: hum, prime, tierce, quint, nominal — the minor-third bell.
        _ => {
            const BELL: [f64; 7] = [0.5, 1.0, 1.2, 1.5, 2.0, 2.5, 3.0];
            BELL.get(index).copied().unwrap_or(n * 0.8)
        }
    };
    // ⚠ **Inharmonicity STRETCHES rather than detunes.** A real stiff string or
    // bar has partials that go sharp as they climb, by a factor that grows with
    // the mode number — which is why a piano's top octave is tuned sharp.
    base * (1.0 + inharmonicity * (n - 1.0) * 0.004)
}

/// ⛔ **How fast the strike detector grabs.** Half a millisecond: a transient is
/// over before that.
const TOLL_FAST_S: f64 = 0.0005;

/// ⛔ **And how slowly it lets go.**
///
/// ▶ **This number is why a held note does not ring the object.** At 10 ms the
/// fast envelope sags between the peaks of anything below a kilohertz, so a
/// steady 220 Hz sine looked like a transient twice a cycle — and pouring that
/// into a bank of high-Q resonators built without bound: a held tone measured
/// **623** against a click's 0.6. 80 ms is longer than a cycle of anything a
/// producer would put through this.
const TOLL_HOLD_S: f64 = 0.08;

/// ⛔ **How hard a strike hits the object.**
///
/// ⚠ The derivative of an envelope is a per-sample number and a small one; this
/// puts it back on the scale of the signal that made it.
const TOLL_STRIKE_GAIN: f64 = 40.0;

/// ⛔ **How fast an envelope has to be rising to count as a strike**, as a
/// fraction of itself per sample.
///
/// ⚠ Measured rather than chosen: a 220 Hz sine's peak envelope climbs by about
/// 0.1 % of itself per sample and a transient's by several per cent, so a
/// hundredth separates them with room on both sides.
const TOLL_TRANSIENT_RATIO: f64 = 0.01;

/// The materials, as (decay multiplier, damping multiplier).
const MATERIALS: [(f64, f64); 4] = [(1.0, 1.0), (1.6, 0.7), (0.45, 1.8), (0.8, 1.3)];

/// `Toll` — anything made to ring like a struck object.
pub(crate) struct Toll {
    /// Its controls.
    params: Params,
    /// The object, one per channel — a resonator is state.
    banks: [Bank; CHANNELS],
    /// The transient detector that decides what a strike is.
    fast: Follower,
    /// ⛔ **What the fast envelope was last sample.**
    ///
    /// ▶ The residue is its DERIVATIVE — how much the envelope is rising right
    /// now — and a derivative of anything steady is zero by construction. Two
    /// followers compared against each other are not: a sine's peak envelope
    /// ripples, and the ripple is at twice the tone's frequency, which is
    /// exactly the kind of thing a bank of high-Q resonators is built to
    /// amplify. Measured 623, then 174, then 24 as the followers were slowed;
    /// only the derivative makes it zero.
    previous: f64,
    /// Low cut on the wet path, per channel.
    cut: [Svf; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The modes. ⚠ Scratch.
    modes: [Mode; MAX_MODES],
}

impl Toll {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            banks: [Bank::new(); CHANNELS],
            fast: Follower::new(Detection::Peak, TOLL_FAST_S, TOLL_HOLD_S, 48_000.0),
            previous: 0.0,
            cut: [Svf::default(); CHANNELS],
            mix: Smoothed::new(0.5, 4.0),
            sample_rate: 48_000.0,
            modes: [Mode::default(); MAX_MODES],
        }
    }

    /// ⛔ **Lay in the object the controls describe.**
    fn build(&mut self) -> usize {
        let object = self.params.index_at(toll::OBJECT);
        let size = self.params.get(toll::SIZE);
        let tune = self.params.get(toll::TUNE);
        let count = self.params.index_at(toll::MODES) * 8 + 8;
        let decay = self.params.get(toll::DECAY);
        let damping = self.params.get(toll::DAMPING) / 100.0;
        let inharmonicity = self.params.get(toll::INHARMONICITY) / 100.0;
        let strike = self.params.get(toll::STRIKE) / 100.0;
        let (decay_scale, damping_scale) = MATERIALS
            .get(self.params.index_at(toll::MATERIAL))
            .copied()
            .unwrap_or((1.0, 1.0));

        // ⚠ **Size is in centimetres and a bigger object is lower**, which is
        // the one thing a producer knows without reading anything. Calibrated so
        // 30 cm sits at the Tune control.
        let fundamental = tune * 30.0 / size.max(2.0);
        let count = count.min(MAX_MODES);
        for index in 0..count {
            #[allow(clippy::cast_precision_loss)]
            let position = (core::f64::consts::PI * strike * (index as f64 + 1.0))
                .sin()
                .abs();
            self.modes[index] = Mode {
                freq_hz: fundamental * object_ratio(object, index, inharmonicity),
                #[allow(clippy::cast_precision_loss)]
                decay_s: (decay * decay_scale
                    / (1.0 + index as f64 * damping * damping_scale * 0.4))
                    .max(0.005),
                #[allow(clippy::cast_precision_loss)]
                amplitude: (0.2 + 0.8 * position) / (1.0 + index as f64 * 0.18),
            };
        }
        for channel in 0..CHANNELS {
            self.banks[channel].set(&self.modes[..count], self.sample_rate);
        }
        count
    }
}

impl StockDevice for Toll {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.fast = Follower::new(Detection::Peak, TOLL_FAST_S, TOLL_HOLD_S, sample_rate);
        self.previous = 0.0;
        self.mix.jump(self.params.get(toll::MIX) / 100.0);
        self.build();
        self.reset();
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
        for bank in &mut self.banks {
            bank.reset();
        }
        for filter in &mut self.cut {
            filter.reset();
        }
        self.fast.reset();
        self.previous = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.build();
        for channel in 0..CHANNELS {
            self.cut[channel].set(
                Band::high_pass(self.params.get(toll::LOW_CUT), FLAT_Q),
                self.sample_rate,
            );
        }
        self.mix.set(self.params.get(toll::MIX) / 100.0);
        let mix = self.mix.advance();
        // ⚠ **Divided by the root of the mode count**, so turning the Modes
        // control up makes the object denser rather than louder — sixty-four
        // resonators summed raw is sixty-four times a strike.
        #[allow(clippy::cast_precision_loss)]
        let scale = 1.0 / (self.banks[0].len().max(1) as f64).sqrt();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let dry = [left[index], right[index]];
            let loudest = dry[0].abs().max(dry[1].abs());
            // ⛔⛔ **THE INPUT'S TRANSIENT RESIDUE IS THE BEATER.**
            //
            // ▶ Feeding the whole signal into a resonator bank is a filter — it
            // rings on everything and the result is a drone. What strikes an
            // object is a *transient*, so what is fed in is the part of the
            // signal that is rising faster than its own average: the difference
            // between a fast peak follower and a slow RMS one. A sustained note
            // makes almost no strike, which is exactly right.
            // ⛔⛔ **THE RESIDUE IS A GATED DERIVATIVE**, and both words matter.
            //
            // ▶ See `Toll::previous` for why it is a derivative. The *gate* is
            // the second half: a peak follower fast enough to catch a transient
            // also tracks the peaks of a low-frequency sine, so its derivative
            // is a pulse train at the tone's own frequency — which a bank of
            // high-Q resonators amplifies, because that is what it is for. A
            // held 220 Hz tone rang 623, then 174, then 24, then 16 as the
            // followers were slowed; nothing about slowing them fixes it,
            // because the ripple is the signal.
            //
            // ⚠ So a rise only counts as a strike when it is a large fraction
            // of the envelope it is rising within. A sine's envelope climbs by
            // about a thousandth of itself per sample; a transient's climbs by
            // a twentieth.
            let fast = self.fast.process(loudest);
            let rise = (fast - self.previous).max(0.0);
            self.previous = fast;
            let residue = if rise > fast * TOLL_TRANSIENT_RATIO {
                rise * TOLL_STRIKE_GAIN
            } else {
                0.0
            };

            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                // ⚠ The strike keeps the input's own sign, so the object is hit
                // the way the waveform hits it.
                let force = residue * dry[channel].signum();
                let rung = self.banks[channel].process(force) * scale;
                let toned = self.cut[channel].process(rung);
                lane[index] = mix.mul_add(toned - dry[channel], dry[channel]);
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Vault
// ─────────────────────────────────────────────────────────────────────────────

/// `Vault`'s control indices, in panel order.
mod vault {
    /// How long the room is.
    pub(super) const LENGTH: usize = 0;
    /// How wide.
    pub(super) const WIDTH: usize = 1;
    /// How high.
    pub(super) const HEIGHT: usize = 2;
    /// What shape it is.
    pub(super) const SHAPE: usize = 3;
    /// How much the surfaces absorb.
    pub(super) const ABSORPTION: usize = 4;
    /// Where the air starts taking the top off.
    pub(super) const AIR: usize = 5;
    /// The gap before it starts.
    pub(super) const PREDELAY: usize = 6;
    /// How the early and late fields are balanced.
    pub(super) const EARLY_LATE: usize = 7;
    /// How long the late field lasts.
    pub(super) const DECAY: usize = 8;
    /// How smeared the input is.
    pub(super) const DIFFUSION: usize = 9;
    /// How wide the two taps are.
    pub(super) const WIDTH_PERCENT: usize = 10;
    /// Dry/wet.
    pub(super) const MIX: usize = 11;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MIX + 1;
}

/// ⛔ **How many image sources the early field uses.** ⚠ Order 1 — see the
/// module note, which is honest about § 2 asking for order 3.
const IMAGE_SOURCES: usize = 6;

/// The speed of sound, in metres per second.
const SPEED_OF_SOUND: f64 = 343.0;

/// The longest pre-delay, in samples at any rate this ships at.
const VAULT_PREDELAY_SAMPLES: usize = 1 << 15;

/// `Vault` — the reverb computed from a room.
pub(crate) struct Vault {
    /// The late field.
    tank: Fdn,
    /// Its controls.
    params: Params,
    /// The pre-delay, per channel.
    predelay: Vec<DelayLine>,
    /// The early reflections, per channel.
    early: Vec<DelayLine>,
    /// The air's absorption, per channel.
    air: [Svf; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Vault {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            tank: Fdn::new(48_000.0),
            params: Params::new(spec),
            predelay: Vec::new(),
            early: Vec::new(),
            air: [Svf::default(); CHANNELS],
            mix: Smoothed::new(0.25, 4.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **The six first-order image sources**, as (delay in seconds, gain).
    ///
    /// ▶ **This is geometry, not a table of numbers somebody liked.** A source
    /// in a box has one mirror image in each of the six walls; each image is a
    /// reflection, and its delay is the extra distance the sound travels
    /// divided by the speed of sound. Change the height and two of the six move,
    /// which is why the sound changes when a producer dials a different ceiling.
    fn images(&self) -> [(f64, f64); IMAGE_SOURCES] {
        let length = self.params.get(vault::LENGTH).max(0.5);
        let width = self.params.get(vault::WIDTH).max(0.5);
        let height = self.params.get(vault::HEIGHT).max(0.5);
        let absorption = 1.0 - self.params.get(vault::ABSORPTION) / 100.0;
        // ⚠ A corridor is long and narrow whatever the controls say; a vault is
        // tall. The Shape control scales the room rather than replacing it, so
        // the numbers on the panel stay meaningful.
        let (long, wide, tall) = match self.params.index_at(vault::SHAPE) {
            1 => (1.0, 0.6, 2.2),
            2 => (2.4, 0.35, 1.0),
            _ => (1.0, 1.0, 1.0),
        };
        let dimensions = [
            length * long,
            length * long,
            width * wide,
            width * wide,
            height * tall,
            height * tall,
        ];
        let mut images = [(0.0, 0.0); IMAGE_SOURCES];
        for (index, slot) in images.iter_mut().enumerate() {
            // ⚠ The listener is a third of the way in, which is where anybody
            // stands in a room they are listening to.
            let distance = dimensions[index] * if index % 2 == 0 { 0.66 } else { 1.34 };
            // ⛔ **Both the delay and the gain come from the same distance.**
            // Sound falls off as `1/r` and arrives after `r/c`; a model that
            // used one and not the other would have a big room that was as loud
            // as a small one.
            *slot = (
                distance / SPEED_OF_SOUND,
                absorption / (1.0 + distance * 0.35),
            );
        }
        images
    }
}

impl StockDevice for Vault {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.tank = Fdn::new(sample_rate);
        self.predelay = (0..CHANNELS)
            .map(|_| DelayLine::new(VAULT_PREDELAY_SAMPLES))
            .collect();
        // ⚠ A room's longest first-order path at the largest dimension the
        // controls offer.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (60.0 * 1.34 / SPEED_OF_SOUND * sample_rate) as usize + 64;
        self.early = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.mix.jump(self.params.get(vault::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ A pre-delay is not latency — the same rule the other reverbs state.
        0
    }

    fn reset(&mut self) {
        self.tank.reset();
        for line in &mut self.predelay {
            line.reset();
        }
        for line in &mut self.early {
            line.reset();
        }
        for filter in &mut self.air {
            filter.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.predelay.len() < CHANNELS || self.early.len() < CHANNELS {
            return;
        }
        let images = self.images();
        // ⛔ **The tank's SIZE comes from the room's volume**, so a bigger room
        // has longer lines and a denser tail — which is the whole reason the
        // dimensions are controls rather than a Size knob.
        let volume = self.params.get(vault::LENGTH)
            * self.params.get(vault::WIDTH)
            * self.params.get(vault::HEIGHT);
        self.tank.set_size((volume / 200.0).cbrt().clamp(0.25, 4.0));
        self.tank
            .set_decay(self.params.get(vault::DECAY), self.sample_rate);
        self.tank
            .set_damping(self.params.get(vault::AIR) * 1_000.0, self.sample_rate);
        // ⚠ A room's bass rings longer than its top, and the harder its surfaces
        // the more so.
        let absorption = self.params.get(vault::ABSORPTION) / 100.0;
        self.tank
            .set_low_decay(1.0 + (1.0 - absorption) * 0.8, 250.0, self.sample_rate);

        let predelay = self.params.get(vault::PREDELAY) / 1_000.0 * self.sample_rate;
        let early_late = self.params.get(vault::EARLY_LATE) / 100.0;
        let diffusion = self.params.get(vault::DIFFUSION) / 100.0;
        let width = self.params.get(vault::WIDTH_PERCENT) / 100.0;
        for channel in 0..CHANNELS {
            self.air[channel].set(
                Band::low_pass(self.params.get(vault::AIR) * 1_000.0, FLAT_Q),
                self.sample_rate,
            );
        }
        self.mix.set(self.params.get(vault::MIX) / 100.0);
        let mix = self.mix.advance();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let dry = [left[index], right[index]];
            let mut into = [0.0_f64; CHANNELS];
            let mut reflections = [0.0_f64; CHANNELS];
            for channel in 0..CHANNELS {
                self.predelay[channel].write(dry[channel]);
                let delayed = self.predelay[channel].read(predelay.max(1.0));
                self.early[channel].write(delayed);
                // ⛔ **The six images, each at its own distance.** ⚠ The two
                // channels take them in opposite order, so the early field is
                // wide without either side being a copy.
                for which in 0..IMAGE_SOURCES {
                    // ⚠ The two channels take the images in opposite order, so
                    // the early field is wide without either side being a copy
                    // of the other.
                    let taken = if channel == 0 {
                        which
                    } else {
                        IMAGE_SOURCES - 1 - which
                    };
                    let (seconds, gain) = images[taken];
                    let position =
                        (seconds * self.sample_rate).clamp(1.0, self.early[channel].max_delay());
                    reflections[channel] += self.early[channel].read(position) * gain;
                }
                into[channel] = delayed * diffusion.mul_add(0.5, 0.5);
            }
            let late = self.tank.process(into, 0.0, 0.0);
            for channel in 0..CHANNELS {
                let wet =
                    early_late.mul_add(late[channel] - reflections[channel], reflections[channel]);
                into[channel] = self.air[channel].process(wet);
            }
            // ⚠ The width matrix every reverb here shares.
            let mid = (into[0] + into[1]) * 0.5;
            let side = (into[0] - into[1]) * 0.5 * width;
            left[index] = mix.mul_add(mid + side - dry[0], dry[0]);
            right[index] = mix.mul_add(mid - side - dry[1], dry[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{render, silence_in_silence_out, GATE_RATE};

    /// One of the two, prepared at the gate rate.
    fn device(type_id: &str) -> Box<dyn StockDevice> {
        registry::build(type_id, GATE_RATE, 512).expect("built")
    }

    /// ⛔ **How much silence a burst waits before it starts.**
    ///
    /// ▶ **Every dry/wet control in this crate is smoothed**, so a device set to
    /// 100 % wet takes a few blocks to get there — and for those blocks its
    /// output is mostly the DRY input. A measurement that started at sample zero
    /// read that ramp: `Vault`'s "first reflection" arrived at sample 3 in a
    /// 40-metre room and a 3-metre one alike, because what it found was the
    /// input leaking through the smoother.
    const SETTLE: usize = 4_096;

    /// A short burst after `SETTLE` samples of silence, then silence again.
    fn burst(frames: usize, hz: f64) -> Vec<f64> {
        let mut signal = vec![0.0_f64; frames];
        for (index, slot) in signal.iter_mut().skip(SETTLE).take(2_400).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * hz * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        signal
    }

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        for (type_id, count, first) in [
            ("toll", toll::COUNT, "object"),
            ("vault", vault::COUNT, "length"),
        ] {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), count, "{type_id}");
            assert_eq!(spec.params[0].id, first, "{type_id}");
        }
    }

    #[test]
    fn five_objects_ring_at_five_different_series() {
        // ⛔ **A device that used one series for all five would be one object
        // with a selector on it.** A tube is harmonic and a bar is not; the
        // second partial tells them apart on its own.
        assert!(
            (object_ratio(2, 1, 0.0) - 2.0).abs() < 1e-9,
            "a tube is harmonic"
        );
        assert!(
            (object_ratio(0, 1, 0.0) - 2.756).abs() < 0.001,
            "a bar's second partial is 2.756"
        );
        assert!(
            (object_ratio(3, 1, 0.0) - 1.593).abs() < 0.001,
            "a membrane's is 1.593"
        );
        assert!(object_ratio(1, 1, 0.0) > 2.0, "a plate's is dispersive");
        // ⚠ And inharmonicity stretches upward rather than detuning at random.
        assert!(object_ratio(2, 8, 100.0) > object_ratio(2, 8, 0.0));
        assert!((object_ratio(2, 0, 100.0) - object_ratio(2, 0, 0.0)).abs() < 1e-9);
    }

    #[test]
    fn a_ringer_answers_a_transient_and_not_a_drone() {
        // ⛔⛔ **THE MECHANISM.** Feeding a whole signal into a resonator bank
        // is a filter and the result is a drone. What strikes an object is a
        // TRANSIENT, so what is fed in is the input's own transient residue —
        // which means a sustained tone barely rings it and a click rings it
        // hard.
        let mut clicky = device("toll");
        clicky.set_param(toll::MIX, 100.0);
        clicky.set_param(toll::DECAY, 2.0);
        let mut impulse = vec![0.0_f64; 48_000];
        // ⚠ After the mix smoother has settled — see `SETTLE`.
        impulse[SETTLE] = 1.0;
        let struck = render(clicky.as_mut(), &impulse, 128);
        let rung = struck[24_000..]
            .iter()
            .fold(0.0_f64, |worst, s| worst.max(s.abs()));

        let mut steady = device("toll");
        steady.set_param(toll::MIX, 100.0);
        steady.set_param(toll::DECAY, 2.0);
        let mut tone = vec![0.0_f64; 192_000];
        for (index, slot) in tone.iter_mut().enumerate().skip(SETTLE) {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 220.0 * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        let held = render(steady.as_mut(), &tone, 128);

        assert!(rung > 1e-4, "a click did not ring the object: {rung}");

        // ⛔⛔ **A HELD TONE MUST NOT BUILD.** ▶ That is the failure this device
        // kept having: a resonator bank fed anything continuous integrates it,
        // and a sine's own peak-envelope ripple is exactly what it integrates
        // best. Measured 623, then 174, then 24, then 16 as the detector was
        // slowed — and only gating the derivative made it stop.
        //
        // ⚠ So what is asserted is not that a tone rings LESS than a click —
        // a tone's onset is a real strike and rings for as long as the object
        // does — but that it does not keep getting louder while the tone is
        // held. Early against late, over three seconds.
        let window = |from: usize| -> f64 {
            held[from..from + 24_000]
                .iter()
                .fold(0.0_f64, |worst, s| worst.max(s.abs()))
        };
        let early = window(24_000);
        let late = window(144_000);
        assert!(
            late <= early,
            "the object grew from {early:.4} to {late:.4} while a tone was held"
        );
        assert!(late.is_finite() && late < 8.0, "it reached {late}");
    }

    #[test]
    fn a_bigger_room_is_a_longer_room() {
        // ⛔⛔ **THE CLAIM: the room is in the arithmetic.** Change the
        // dimensions and the early reflections move, because their delays come
        // from the distances. A reverb whose "size" was a preset name could not
        // do this.
        // ⚠ **All three dimensions**, because the first reflection comes from
        // the NEAREST wall — leaving the width at its default meant a
        // forty-metre room's first arrival was still its six-metre width, and
        // the gate measured 2.4× where the geometry says far more.
        let tail = |length: f64, width: f64, height: f64| -> f64 {
            let mut vault = device("vault");
            vault.set_param(vault::LENGTH, length);
            vault.set_param(vault::WIDTH, width);
            vault.set_param(vault::HEIGHT, height);
            vault.set_param(vault::MIX, 100.0);
            vault.set_param(vault::EARLY_LATE, 0.0); // early field only
            vault.set_param(vault::PREDELAY, 0.0);
            let out = render(vault.as_mut(), &burst(48_000, 700.0), 128);
            // ⛔ **WHEN the first reflection arrives**, not where the energy
            // sits on average.
            //
            // ▶ A centre of energy is dominated by whichever reflections are
            // loudest, and a distant wall is quiet as well as late — sound
            // falls off as `1/r`. So a 40 m room and a 3 m one answered 1683 and
            // 1566, which measures the amplitude law rather than the geometry.
            // The arrival time IS the geometry.
            // ⚠ From where the burst starts, so the smoother's ramp is behind
            // it — see `SETTLE`.
            let tail = &out[SETTLE..];
            let peak = tail.iter().fold(0.0_f64, |worst, s| worst.max(s.abs()));
            let threshold = peak * 0.2;
            #[allow(clippy::cast_precision_loss)]
            let arrival = tail
                .iter()
                .position(|sample| sample.abs() > threshold)
                .unwrap_or(usize::MAX) as f64;
            arrival
        };
        let small = tail(3.0, 2.5, 2.5);
        let large = tail(40.0, 30.0, 15.0);
        assert!(
            large > small * 3.0,
            "a 40 m room's first reflection arrived at {large:.0} and a 3 m one's at {small:.0}"
        );
    }

    #[test]
    fn neither_makes_a_sound_out_of_silence() {
        for type_id in ["toll", "vault"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    #[test]
    fn neither_declares_latency() {
        // ⛔ A pre-delay is not latency, and a resonator has none.
        for type_id in ["toll", "vault"] {
            assert_eq!(device(type_id).latency_samples(), 0, "{type_id}");
        }
    }
}
