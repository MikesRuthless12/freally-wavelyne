// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Resonator
// ─────────────────────────────────────────────────────────────────────────────

use super::{resonator, FLAT_Q};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Svf};
use crate::modal::{Bank, Mode, MAX_MODES, MEMBRANE_RATIOS};

// `Wavelyne Resonator`'s control indices, in panel order.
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
        // Plate: dispersive, the same relation `Wavelyne Cymbals` uses.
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
const RESONATOR_FAST_S: f64 = 0.0005;

/// ⛔ **And how slowly it lets go.**
///
/// ▶ **This number is why a held note does not ring the object.** At 10 ms the
/// fast envelope sags between the peaks of anything below a kilohertz, so a
/// steady 220 Hz sine looked like a transient twice a cycle — and pouring that
/// into a bank of high-Q resonators built without bound: a held tone measured
/// **623** against a click's 0.6. 80 ms is longer than a cycle of anything a
/// producer would put through this.
const RESONATOR_HOLD_S: f64 = 0.08;

/// ⛔ **How hard a strike hits the object.**
///
/// ⚠ The derivative of an envelope is a per-sample number and a small one; this
/// puts it back on the scale of the signal that made it.
const RESONATOR_STRIKE_GAIN: f64 = 40.0;

/// ⛔ **How fast an envelope has to be rising to count as a strike**, as a
/// fraction of itself per sample.
///
/// ⚠ Measured rather than chosen: a 220 Hz sine's peak envelope climbs by about
/// 0.1 % of itself per sample and a transient's by several per cent, so a
/// hundredth separates them with room on both sides.
const RESONATOR_TRANSIENT_RATIO: f64 = 0.01;

/// The materials, as (decay multiplier, damping multiplier).
const MATERIALS: [(f64, f64); 4] = [(1.0, 1.0), (1.6, 0.7), (0.45, 1.8), (0.8, 1.3)];

/// `Wavelyne Resonator` — anything made to ring like a struck object.
pub(crate) struct Resonator {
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

impl Resonator {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            banks: [Bank::new(); CHANNELS],
            fast: Follower::new(
                Detection::Peak,
                RESONATOR_FAST_S,
                RESONATOR_HOLD_S,
                48_000.0,
            ),
            previous: 0.0,
            cut: [Svf::default(); CHANNELS],
            mix: Smoothed::glide(0.5),
            sample_rate: 48_000.0,
            modes: [Mode::default(); MAX_MODES],
        }
    }

    /// ⛔ **Lay in the object the controls describe.**
    fn build(&mut self) -> usize {
        let object = self.params.index_at(resonator::OBJECT);
        let size = self.params.get(resonator::SIZE);
        let tune = self.params.get(resonator::TUNE);
        let count = self.params.index_at(resonator::MODES) * 8 + 8;
        let decay = self.params.get(resonator::DECAY);
        let damping = self.params.get(resonator::DAMPING) / 100.0;
        let inharmonicity = self.params.get(resonator::INHARMONICITY) / 100.0;
        let strike = self.params.get(resonator::STRIKE) / 100.0;
        let (decay_scale, damping_scale) = MATERIALS
            .get(self.params.index_at(resonator::MATERIAL))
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

impl StockDevice for Resonator {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.fast = Follower::new(
            Detection::Peak,
            RESONATOR_FAST_S,
            RESONATOR_HOLD_S,
            sample_rate,
        );
        self.previous = 0.0;
        self.mix.prepare(sample_rate);
        self.settle();
        self.build();
        self.reset();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(resonator::MIX) / 100.0);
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
                Band::high_pass(self.params.get(resonator::LOW_CUT), FLAT_Q),
                self.sample_rate,
            );
        }
        self.mix.set(self.params.get(resonator::MIX) / 100.0);
        // ⚠ **Divided by the root of the mode count**, so turning the Modes
        // control up makes the object denser rather than louder — sixty-four
        // resonators summed raw is sixty-four times a strike.
        #[allow(clippy::cast_precision_loss)]
        let scale = 1.0 / (self.banks[0].len().max(1) as f64).sqrt();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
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
            // ▶ See `Resonator::previous` for why it is a derivative. The *gate* is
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
            let residue = if rise > fast * RESONATOR_TRANSIENT_RATIO {
                rise * RESONATOR_STRIKE_GAIN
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::space::test_util::{device, SETTLE};
    use crate::testing::{render, GATE_RATE};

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
        let mut clicky = device("resonator");
        clicky.set_param(resonator::MIX, 100.0);
        clicky.set_param(resonator::DECAY, 2.0);
        let mut impulse = vec![0.0_f64; 48_000];
        // ⚠ After the mix smoother has settled — see `SETTLE`.
        impulse[SETTLE] = 1.0;
        let struck = render(clicky.as_mut(), &impulse, 128);
        let rung = struck[24_000..]
            .iter()
            .fold(0.0_f64, |worst, s| worst.max(s.abs()));

        let mut steady = device("resonator");
        steady.set_param(resonator::MIX, 100.0);
        steady.set_param(resonator::DECAY, 2.0);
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
}
