//! `Stance` — the gain, width and mono-fold utility.
//!
//! ⛔ **A utility must do NOTHING when it is set to nothing**, and that is the
//! rule this whole module is written around.
//!
//! ▶ A producer puts a utility on a track to fix one thing: to turn it down, to
//! flip a polarity, to pull the bass to the centre. Everything else on the panel
//! is supposed to be out of the way. So every stage in here is **skipped**
//! rather than run at unity:
//!
//! - The phase rotator is an all-pass pair, and an all-pass at 0° is not the
//!   input — it is the input with its phase smeared across the band. Running it
//!   "at zero" would smear every transient on the track for a control nobody
//!   touched. See [`crate::filter::Hilbert`].
//! - The mono fold is a Linkwitz-Riley crossover, and an LR sum is all-pass
//!   too. Same argument.
//! - The mid/side matrix round-trips exactly in real arithmetic and to within
//!   an ulp in floating point, which is not the same as exactly.
//!
//! ⛔ `at_its_defaults_stance_is_bit_identical` is the gate, and it is a
//! stronger claim than any tolerance: not "close enough", but the same numbers.
//!
//! ⚠ **The DC filter defaults to OFF for this reason**, and it is the only
//! device in the crate where that is the argument rather than taste.

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::filter::{DcBlocker, Hilbert, LinkwitzRiley};
use crate::level::{self, Correlation};

/// `Stance`'s control indices, in panel order.
pub(crate) mod stance {
    /// Output gain.
    pub(super) const GAIN: usize = 0;
    /// Left/right balance.
    pub(super) const BALANCE: usize = 1;
    /// Stereo width.
    pub(super) const WIDTH: usize = 2;
    /// The mono-fold corner.
    pub(super) const MONO_BELOW: usize = 3;
    /// Mid trim.
    pub(super) const MID_TRIM: usize = 4;
    /// Side trim.
    pub(super) const SIDE_TRIM: usize = 5;
    /// Invert the left channel.
    pub(super) const INVERT_L: usize = 6;
    /// Invert the right channel.
    pub(super) const INVERT_R: usize = 7;
    /// Phase rotation, in degrees.
    pub(super) const ROTATE: usize = 8;
    /// Swap the two channels.
    pub(super) const SWAP: usize = 9;
    /// The DC filter.
    pub(super) const DC_FILTER: usize = 10;
    /// The correlation meter's averaging time.
    pub(super) const METER_TIME: usize = 11;
}

/// The corner the DC filter sits at when it is switched on.
///
/// ⚠ Low enough to be inaudible on anything and high enough to actually shift
/// an offset in reasonable time. 5 Hz is the usual answer and it is the usual
/// answer for a reason.
const DC_CORNER_HZ: f64 = 5.0;

/// How many second-order pairs the mono-fold crossover uses. ⚠ 2 is LR4 — see
/// [`LinkwitzRiley`], which is explicit that the polarity rule depends on this.
const FOLD_SECTIONS: usize = 2;

/// `Stance` — gain, width and mono fold.
pub(crate) struct Stance {
    /// Its controls.
    params: Params,
    /// The phase rotator, one per channel. ⚠ Per channel because it is state.
    rotators: [Hilbert; CHANNELS],
    /// The mono-fold crossover, one per channel.
    folds: [LinkwitzRiley; CHANNELS],
    /// The DC filter, one per channel.
    blockers: [DcBlocker; CHANNELS],
    /// Output gain, smoothed.
    gain: Smoothed,
    /// The balance's left multiplier, smoothed.
    balance_left: Smoothed,
    /// Its right multiplier.
    balance_right: Smoothed,
    /// Width, smoothed — a drag across it is a very audible step otherwise.
    width: Smoothed,
    /// Mid trim, smoothed.
    mid: Smoothed,
    /// Side trim, smoothed.
    side: Smoothed,
    /// ⛔ **The correlation meter** — § acceptance: within 0.01 of the analytic
    /// value. Read through [`StockDevice::correlation`].
    meter: Correlation,
    /// What the meter last answered, taken once per block.
    last_correlation: f64,
    /// The averaging time the meter was built with, in seconds.
    meter_seconds: f64,
    /// Where the fold's crossover currently sits.
    fold_hz: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Stance {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            rotators: [Hilbert::new(); CHANNELS],
            folds: [LinkwitzRiley::default(), LinkwitzRiley::default()],
            blockers: [DcBlocker::default(); CHANNELS],
            gain: Smoothed::glide(1.0),
            balance_left: Smoothed::glide(1.0),
            balance_right: Smoothed::glide(1.0),
            width: Smoothed::glide(1.0),
            mid: Smoothed::glide(1.0),
            side: Smoothed::glide(1.0),
            meter: Correlation::new(0.3, 48_000.0),
            last_correlation: 0.0,
            meter_seconds: 0.3,
            fold_hz: 0.0,
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **Is the mono fold doing anything?**
    ///
    /// ⚠ **At the control's own minimum it is off**, and that is a real answer
    /// rather than a shortcut: there is nothing below 20 Hz on a record to fold,
    /// and an LR crossover left running would put its all-pass sum on the track
    /// for no benefit. The panel reads "20 Hz", which is exactly what it does.
    fn folding(&self) -> bool {
        let corner = self.params.get(stance::MONO_BELOW);
        self.params
            .spec()
            .params
            .get(stance::MONO_BELOW)
            .is_some_and(|param| corner > param.min)
    }
}

impl StockDevice for Stance {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn correlation(&self) -> Option<f64> {
        Some(self.last_correlation)
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.fold_hz = self.params.get(stance::MONO_BELOW);
        for channel in 0..CHANNELS {
            self.folds[channel] = LinkwitzRiley::new(self.fold_hz, FOLD_SECTIONS, sample_rate);
            self.blockers[channel] = DcBlocker::new(DC_CORNER_HZ, sample_rate);
            self.rotators[channel] = Hilbert::new();
        }
        self.meter_seconds = self.params.get(stance::METER_TIME) / 1_000.0;
        self.meter = Correlation::new(self.meter_seconds, sample_rate);
        for glide in [
            &mut self.gain,
            &mut self.balance_left,
            &mut self.balance_right,
            &mut self.width,
            &mut self.mid,
            &mut self.side,
        ] {
            glide.prepare(sample_rate);
        }
        self.settle();
    }

    fn settle(&mut self) {
        self.gain
            .jump(level::from_db(self.params.get(stance::GAIN)));
        let (left, right) = level::balance_gains(self.params.get(stance::BALANCE));
        self.balance_left.jump(left);
        self.balance_right.jump(right);
        self.width.jump(self.params.get(stance::WIDTH) / 100.0);
        self.mid
            .jump(level::from_db(self.params.get(stance::MID_TRIM)));
        self.side
            .jump(level::from_db(self.params.get(stance::SIDE_TRIM)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ Nothing in here looks ahead and nothing oversamples. The phase
        // rotator is all-pass, which is a phase shift and not a delay.
        0
    }

    fn reset(&mut self) {
        for channel in 0..CHANNELS {
            self.rotators[channel].reset();
            self.folds[channel].reset();
            self.blockers[channel].reset();
        }
        self.meter = Correlation::new(self.meter_seconds, self.sample_rate);
        self.last_correlation = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let swap = self.params.on(stance::SWAP);
        let invert = [
            self.params.on(stance::INVERT_L),
            self.params.on(stance::INVERT_R),
        ];
        let degrees = self.params.get(stance::ROTATE);
        // ⛔ Skipped, not run at zero — see the module note.
        let rotating = degrees != 0.0;
        let radians = degrees.to_radians();
        // ⚠ The angle is per block, so its `cos` and `sin` are too — they were
        // taken per sample per channel inside `rotate`.
        let (cos, sin) = (radians.cos(), radians.sin());
        let folding = self.folding();
        let blocking = self.params.on(stance::DC_FILTER);

        if folding {
            let corner = self.params.get(stance::MONO_BELOW);
            if (corner - self.fold_hz).abs() > f64::EPSILON {
                self.fold_hz = corner;
                for fold in &mut self.folds {
                    fold.set_frequency(corner, self.sample_rate);
                }
            }
        }

        let seconds = self.params.get(stance::METER_TIME) / 1_000.0;
        if (seconds - self.meter_seconds).abs() > f64::EPSILON {
            self.meter_seconds = seconds;
            // ⚠ A new meter, not a re-poled one: the running means it holds
            // were averaged over a different window and blending the two
            // would make the reading depend on when the knob was moved.
            self.meter = Correlation::new(seconds, self.sample_rate);
        }

        self.gain.set(level::from_db(self.params.get(stance::GAIN)));
        let (target_left, target_right) = level::balance_gains(self.params.get(stance::BALANCE));
        self.balance_left.set(target_left);
        self.balance_right.set(target_right);
        self.width.set(self.params.get(stance::WIDTH) / 100.0);
        self.mid
            .set(level::from_db(self.params.get(stance::MID_TRIM)));
        self.side
            .set(level::from_db(self.params.get(stance::SIDE_TRIM)));

        let frames = block.frames();
        let [left_lane, right_lane] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let gain = self.gain.advance();
            let balance = [self.balance_left.advance(), self.balance_right.advance()];
            let width = self.width.advance();
            let mid_trim = self.mid.advance();
            let side_trim = self.side.advance();
            // ⛔ Skipped when it would be an identity — see the module note.
            // The round trip is exact in real arithmetic and an ulp out in
            // floating point, and an ulp is not "bit identical".
            let matrixing = width != 1.0 || mid_trim != 1.0 || side_trim != 1.0;
            let source = [left_lane[index], right_lane[index]];
            // ⛔ **Swap first.** Everything after this — invert, balance, the
            // mid/side matrix — is about *sides*, and a producer who swapped
            // the channels means the side that is now on the left.
            let mut pair = if swap { [source[1], source[0]] } else { source };

            for ((sample, flip), tilt) in pair.iter_mut().zip(invert).zip(balance) {
                if flip {
                    *sample = -*sample;
                }
                *sample *= gain * tilt;
            }

            if rotating {
                for (sample, rotator) in pair.iter_mut().zip(self.rotators.iter_mut()) {
                    *sample = rotator.rotate_by(*sample, cos, sin);
                }
            }

            if matrixing {
                let mid = (pair[0] + pair[1]) * 0.5 * mid_trim;
                let side = (pair[0] - pair[1]) * 0.5 * side_trim * width;
                pair = [mid + side, mid - side];
            }

            if folding {
                // ⛔ **The two halves are summed to mono, the top is not.**
                // ⚠ `(low_l + low_r) * 0.5` rather than `low_l + low_r`: a
                // correlated pair keeps its level and an anti-correlated one
                // cancels, which is what a mono fold is for. Summing without
                // the half would make every centred bass 6 dB louder the
                // moment the control was touched.
                let (low_left, high_left) = self.folds[0].split(pair[0]);
                let (low_right, high_right) = self.folds[1].split(pair[1]);
                let mono = (low_left + low_right) * 0.5;
                pair = [mono + high_left, mono + high_right];
            }

            if blocking {
                for (sample, blocker) in pair.iter_mut().zip(self.blockers.iter_mut()) {
                    *sample = blocker.process(*sample);
                }
            }

            self.meter.push(pair[0], pair[1]);
            left_lane[index] = pair[0];
            right_lane[index] = pair[1];
        }
        // ⚠ Once per block. The meter is a display and a display updated per
        // sample is a display nobody can read.
        self.last_correlation = self.meter.value();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{render_stereo, sine, GATE_RATE};

    /// A `Stance` prepared at the gate rate.
    fn stance() -> Box<dyn StockDevice> {
        registry::build("stance", GATE_RATE, 512).expect("stance is built")
    }

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("stance").expect("in the roster");
        for (index, id) in [
            (stance::GAIN, "gain"),
            (stance::BALANCE, "balance"),
            (stance::WIDTH, "width"),
            (stance::MONO_BELOW, "mono_below"),
            (stance::MID_TRIM, "mid_trim"),
            (stance::SIDE_TRIM, "side_trim"),
            (stance::INVERT_L, "invert_l"),
            (stance::INVERT_R, "invert_r"),
            (stance::ROTATE, "rotate"),
            (stance::SWAP, "swap"),
            (stance::DC_FILTER, "dc_filter"),
            (stance::METER_TIME, "meter_time"),
        ] {
            assert_eq!(spec.params[index].id, id, "index {index}");
        }
        assert_eq!(spec.params.len(), 12);
    }

    #[test]
    fn at_its_defaults_stance_is_bit_identical() {
        // ⛔⛔ **THE CLAIM THE WHOLE MODULE IS BUILT AROUND.** Not "close
        // enough" — the same numbers. A utility a producer put on a track to
        // turn it down must not be smearing the phase of everything else with
        // an all-pass nobody asked for.
        let left = sine(220.0, 0.4, 4_096, GATE_RATE);
        let right = sine(3_100.0, 0.3, 4_096, GATE_RATE);
        let mut device = stance();
        let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 64);
        assert_eq!(out_left, left, "the left channel was not passed through");
        assert_eq!(out_right, right, "the right channel was not passed through");
    }

    #[test]
    fn width_at_zero_is_mono_and_at_two_hundred_is_side_only() {
        let left = sine(500.0, 0.5, 8_192, GATE_RATE);
        let right: Vec<f64> = left.iter().map(|sample| -sample).collect();

        // ⚠ An anti-correlated pair is pure side, so folding it to mono is
        // silence — which is the only unambiguous test of a width control.
        let mut device = stance();
        device.set_param(stance::WIDTH, 0.0);
        let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 64);
        // ⚠ The second half, because Width is smoothed: a control dragged from
        // 100 % to 0 slides there over a few blocks rather than stepping, and
        // the slide is the point. Measuring the whole render would be
        // measuring the ramp.
        let peak = out_left[4_096..]
            .iter()
            .chain(out_right[4_096..].iter())
            .fold(0.0_f64, |worst, sample| worst.max(sample.abs()));
        // ⚠ **Not exactly zero, and it never will be.** `Smoothed` is a
        // one-pole: it approaches its target rather than arriving at one. What
        // is being claimed is that the side content is gone, and −140 dB is
        // gone by any measure a producer has.
        assert!(
            peak < 1e-6,
            "width at 0 % left {peak} of an anti-correlated pair"
        );

        // And at 200 % the side is doubled.
        let mut wide = stance();
        wide.set_param(stance::WIDTH, 200.0);
        let (wide_left, _) = render_stereo(wide.as_mut(), &left, &right, 64);
        let peak = wide_left[4_096..]
            .iter()
            .fold(0.0_f64, |worst, sample| worst.max(sample.abs()));
        assert!(
            (peak - 1.0).abs() < 0.01,
            "width at 200 % gave a peak of {peak}"
        );
    }

    #[test]
    fn the_mono_fold_crossover_sums_flat() {
        // ⛔ § acceptance: **within ±0.05 dB**. A mono source is identical on
        // both channels, so folding it must be inaudible — the low half is
        // summed back to what it already was and the crossover's own halves
        // recombine all-pass.
        let mut device = stance();
        device.set_param(stance::MONO_BELOW, 120.0);
        for probe in [40.0, 80.0, 110.0, 120.0, 130.0, 200.0, 1_000.0] {
            let mut fresh = stance();
            fresh.set_param(stance::MONO_BELOW, 120.0);
            let db = crate::testing::measure_db_at(fresh.as_mut(), probe, GATE_RATE);
            assert!(
                db.abs() < 0.05,
                "a centred source moved {db:.4} dB at {probe} Hz"
            );
        }
    }

    #[test]
    fn the_mono_fold_actually_folds_what_is_below_it() {
        // ⚠ The other half: flat on a correlated pair is what a bypass gives
        // too. This one feeds an anti-correlated pair, where a fold is the
        // difference between silence and full level.
        let low = sine(50.0, 0.5, 16_384, GATE_RATE);
        let inverted: Vec<f64> = low.iter().map(|sample| -sample).collect();
        let mut device = stance();
        device.set_param(stance::MONO_BELOW, 300.0);
        let (out_left, _) = render_stereo(device.as_mut(), &low, &inverted, 64);
        let peak = out_left[8_192..]
            .iter()
            .fold(0.0_f64, |worst, sample| worst.max(sample.abs()));
        assert!(
            peak < 0.02,
            "50 Hz out of phase survived the fold at {peak}"
        );
    }

    #[test]
    fn the_correlation_meter_answers_the_analytic_value() {
        // ⛔ § acceptance: **within 0.01 of the analytic value**.
        // ⚠ Three signals whose correlation is known exactly: identical is +1,
        // inverted is −1, and a sine against a cosine of the same frequency is
        // 0 because their product integrates to nothing.
        let base = sine(400.0, 0.5, 48_000, GATE_RATE);
        let inverted: Vec<f64> = base.iter().map(|sample| -sample).collect();
        let quadrature = sine(400.0, 0.5, 48_000, GATE_RATE)
            .iter()
            .enumerate()
            .map(|(n, _)| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 400.0 * n as f64 / GATE_RATE;
                0.5 * phase.cos()
            })
            .collect::<Vec<f64>>();

        for (right, expected) in [(&base, 1.0), (&inverted, -1.0), (&quadrature, 0.0)] {
            let mut device = stance();
            let _ = render_stereo(device.as_mut(), &base, right, 128);
            let reading = device.correlation().expect("stance meters correlation");
            assert!(
                (reading - expected).abs() < 0.01,
                "the meter read {reading} where the analytic value is {expected}"
            );
        }
    }

    #[test]
    fn a_phase_rotation_does_not_change_the_level() {
        // ⚠ The device-level version of `filter`'s own gate: a producer reaches
        // for a rotation to buy headroom, and one that moved the level would be
        // a gain with a confusing name.
        for degrees in [45.0, 90.0, 180.0, -120.0] {
            let mut device = stance();
            device.set_param(stance::ROTATE, degrees);
            let db = crate::testing::measure_db_at(device.as_mut(), 1_000.0, GATE_RATE);
            assert!(db.abs() < 0.1, "{degrees}° moved the level by {db:.4} dB");
        }
    }

    #[test]
    fn invert_and_swap_do_what_they_say() {
        let left = sine(300.0, 0.4, 1_024, GATE_RATE);
        let right = sine(900.0, 0.2, 1_024, GATE_RATE);

        let mut swapped = stance();
        swapped.set_param(stance::SWAP, 1.0);
        let (out_left, out_right) = render_stereo(swapped.as_mut(), &left, &right, 64);
        assert_eq!(out_left, right);
        assert_eq!(out_right, left);

        let mut inverted = stance();
        inverted.set_param(stance::INVERT_L, 1.0);
        let (out_left, out_right) = render_stereo(inverted.as_mut(), &left, &right, 64);
        assert!(out_left
            .iter()
            .zip(&left)
            .all(|(a, b)| (a + b).abs() < 1e-12));
        assert_eq!(out_right, right);
    }

    #[test]
    fn the_balance_is_unity_at_centre_and_not_a_pan() {
        // ⛔ **The two-law rule, at the device.** A balance tilts a signal that
        // is already stereo; a pan places a mono one. A balance that took
        // −3 dB off both sides at centre would cost a mix 3 dB every time
        // somebody reached for a utility. See `crate::level::balance_gains`.
        // ⚠ **Asserted on the samples, not through `measure_db_at`.** A
        // correlation measurement has its own error of a few thousandths of a
        // decibel, which is larger than the thing being claimed — the claim
        // here is *exactly* unity, and a tolerance loose enough for the
        // measurement would also pass a −0.05 dB balance law.
        let signal = sine(1_000.0, 0.5, 2_048, GATE_RATE);
        let mut device = stance();
        let (out_left, out_right) = render_stereo(device.as_mut(), &signal, &signal, 64);
        assert_eq!(out_left, signal, "a centred balance touched the left");
        assert_eq!(out_right, signal, "a centred balance touched the right");

        let (left, right) = level::balance_gains(0.0);
        assert!((left - 1.0).abs() < 1e-12 && (right - 1.0).abs() < 1e-12);

        // ⛔ **And hard over is a real TILT: one side gone, the other
        // untouched.** That second half is the whole point. A pan law hard
        // right would leave the right side +3 dB up; a balance leaves it
        // exactly where it was.
        let long = sine(1_000.0, 0.5, 16_384, GATE_RATE);
        let mut hard = stance();
        hard.set_param(stance::BALANCE, 1.0);
        let (out_left, out_right) = render_stereo(hard.as_mut(), &long, &long, 64);
        // ⚠ The last quarter: `Smoothed` approaches rather than arrives, so a
        // balance dragged hard over slides there. See the width gate above.
        let settled = 12_288;
        let left_peak = out_left[settled..]
            .iter()
            .fold(0.0_f64, |worst, sample| worst.max(sample.abs()));
        let right_peak = out_right[settled..]
            .iter()
            .fold(0.0_f64, |worst, sample| worst.max(sample.abs()));
        assert!(left_peak < 1e-6, "hard right left {left_peak} on the left");
        assert!(
            (right_peak - 0.5).abs() < 1e-9,
            "hard right cost the right side, which read {right_peak}"
        );
    }

    #[test]
    fn a_width_moved_and_moved_back_is_bit_exact_again() {
        // ⛔ **The bypass asks whether Width IS 1.0**, and a glide back to
        // 1.0 used to stop a few ulps short of it for ever — so once a
        // producer had touched the control, `Stance` never went transparent
        // again. See `a_glide_lands_exactly_on_its_target…` in `devices`.
        let left = sine(1_000.0, 0.5, 48_000, GATE_RATE);
        let right = sine(700.0, 0.3, 48_000, GATE_RATE);
        let mut device = stance();
        device.set_param(stance::WIDTH, 50.0);
        let _ = render_stereo(device.as_mut(), &left[..4_800], &right[..4_800], 480);
        device.set_param(stance::WIDTH, 100.0);
        let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 480);
        assert!(
            out_left[24_000..] == left[24_000..] && out_right[24_000..] == right[24_000..],
            "a width moved to 50 % and back to 100 % was not a bypass again"
        );
    }

    #[test]
    fn silence_in_silence_out() {
        assert!(crate::testing::silence_in_silence_out("stance"));
    }
}
