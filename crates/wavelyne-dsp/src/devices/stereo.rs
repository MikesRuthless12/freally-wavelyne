//! `Wavelyne Utility` — the gain, width and mono-fold utility.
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
//! - The width and the mono fold are the studio's (below), which hands a block
//!   back untouched at 100 % with the fold off. Same argument.
//! - The mid/side matrix round-trips exactly in real arithmetic and to within
//!   an ulp in floating point, which is not the same as exactly.
//!
//! ⛔ `at_its_defaults_stance_is_bit_identical` is the gate, and it is a
//! stronger claim than any tolerance: not "close enough", but the same numbers.
//!
//! ⚠ **The DC filter defaults to OFF for this reason**, and it is the only
//! device in the crate where that is the argument rather than taste.
//!
//! ## ⛔⛔ The width and the mono fold are the studio's — TASK-411
//!
//! ▶ *"The name stays, the better DSP goes inside"* (the owner, 2026-11-04).
//! The merge brought Freally Handscore's width ([`wavelyne_studio::width`]):
//! the side scaled by the width, and below the corner the side alone
//! high-passed by a fourth-order Linkwitz–Riley — the mid never touched, so
//! the mono sum is the input's own at every setting. This device folded with
//! a Linkwitz–Riley crossover on BOTH channels, summing the lows to mono: the
//! same side, but the whole mid through the crossover's all-pass. Measured
//! (`tests/never_two_of_the_same.rs`): the two agree on every level — the
//! mono sum, the side's gain at 150 %, −38.3 dB of the side at 40 Hz with the
//! corner at 120 Hz, −0.03 dB at 480 Hz, a flat mid — and the studio's cost
//! a sixteenth as much a block (the crossover on two channels was most of this
//! device's time). So *Width* and *Mono Below* run the studio's, its corner
//! range widened to this control's 20–400 Hz; the gain, balance, polarity,
//! rotation, swap, mid and side trims, DC filter and meter are this device's
//! as they were, and the crossover it folded with is gone from here.

use wavelyne_studio::width::{Width, WidthSettings};
use wavelyne_studio::Processor;

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Narrowed, Params, Smoothed};
use crate::filter::{DcBlocker, Hilbert};
use crate::level::{self, Correlation};

/// `Wavelyne Utility`'s control indices, in panel order.
pub(crate) mod utility {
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

/// `Wavelyne Utility` — gain, width and mono fold.
pub(crate) struct Utility {
    /// Its controls.
    params: Params,
    /// The phase rotator, one per channel. ⚠ Per channel because it is state.
    rotators: [Hilbert; CHANNELS],
    /// ⛔ **The studio's width and mono fold** — see the module note. It
    /// glides the width and cross-fades the fold in and out itself.
    core: Width,
    /// The lanes, carried to the core and back.
    lanes: Narrowed,
    /// The DC filter, one per channel.
    blockers: [DcBlocker; CHANNELS],
    /// Output gain, smoothed.
    gain: Smoothed,
    /// The balance's left multiplier, smoothed.
    balance_left: Smoothed,
    /// Its right multiplier.
    balance_right: Smoothed,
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
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Utility {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            rotators: [Hilbert::new(); CHANNELS],
            core: Width::new(48_000.0, 512),
            lanes: Narrowed::new(),
            blockers: [DcBlocker::default(); CHANNELS],
            gain: Smoothed::glide(1.0),
            balance_left: Smoothed::glide(1.0),
            balance_right: Smoothed::glide(1.0),
            mid: Smoothed::glide(1.0),
            side: Smoothed::glide(1.0),
            meter: Correlation::new(0.3, 48_000.0),
            last_correlation: 0.0,
            meter_seconds: 0.3,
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
        let corner = self.params.get(utility::MONO_BELOW);
        self.params
            .spec()
            .params
            .get(utility::MONO_BELOW)
            .is_some_and(|param| corner > param.min)
    }

    /// ⛔ **What the studio's width core is asked for**: the width (0–200 %
    /// as 0–2) and, while the fold is on, its corner.
    #[allow(clippy::cast_possible_truncation)]
    fn core_settings(&self) -> WidthSettings {
        WidthSettings {
            width: (self.params.get(utility::WIDTH) / 100.0) as f32,
            bass_mono: self.folding(),
            bass_hz: self.params.get(utility::MONO_BELOW) as f32,
        }
    }
}

impl StockDevice for Utility {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn correlation(&self) -> Option<f64> {
        Some(self.last_correlation)
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation)]
        {
            self.core = Width::new(sample_rate as f32, max_block);
        }
        for channel in 0..CHANNELS {
            self.blockers[channel] = DcBlocker::new(DC_CORNER_HZ, sample_rate);
            self.rotators[channel] = Hilbert::new();
        }
        self.meter_seconds = self.params.get(utility::METER_TIME) / 1_000.0;
        self.meter = Correlation::new(self.meter_seconds, sample_rate);
        for glide in [
            &mut self.gain,
            &mut self.balance_left,
            &mut self.balance_right,
            &mut self.mid,
            &mut self.side,
        ] {
            glide.prepare(sample_rate);
        }
        self.settle();
    }

    fn settle(&mut self) {
        self.gain
            .jump(level::from_db(self.params.get(utility::GAIN)));
        let (left, right) = level::balance_gains(self.params.get(utility::BALANCE));
        self.balance_left.jump(left);
        self.balance_right.jump(right);
        let settings = self.core_settings();
        self.core.set(&settings);
        self.core.reset();
        self.mid
            .jump(level::from_db(self.params.get(utility::MID_TRIM)));
        self.side
            .jump(level::from_db(self.params.get(utility::SIDE_TRIM)));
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
            self.blockers[channel].reset();
        }
        self.core.reset();
        self.meter = Correlation::new(self.meter_seconds, self.sample_rate);
        self.last_correlation = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let swap = self.params.on(utility::SWAP);
        let invert = [
            self.params.on(utility::INVERT_L),
            self.params.on(utility::INVERT_R),
        ];
        let degrees = self.params.get(utility::ROTATE);
        // ⛔ Skipped, not run at zero — see the module note.
        let rotating = degrees != 0.0;
        let radians = degrees.to_radians();
        // ⚠ The angle is per block, so its `cos` and `sin` are too — they were
        // taken per sample per channel inside `rotate`.
        let (cos, sin) = (radians.cos(), radians.sin());
        let blocking = self.params.on(utility::DC_FILTER);
        // ⛔ The width and the fold are the core's (TASK-411): set once a block,
        // glided and cross-faded by it, and the whole stage skipped while it is
        // at rest — so the lanes are never narrowed for a stage doing nothing.
        let settings = self.core_settings();
        self.core.set(&settings);
        let shaping = !self.core.bypassed();

        let seconds = self.params.get(utility::METER_TIME) / 1_000.0;
        if (seconds - self.meter_seconds).abs() > f64::EPSILON {
            self.meter_seconds = seconds;
            // ⚠ A new meter, not a re-poled one: the running means it holds
            // were averaged over a different window and blending the two
            // would make the reading depend on when the knob was moved.
            self.meter = Correlation::new(seconds, self.sample_rate);
        }

        self.gain
            .set(level::from_db(self.params.get(utility::GAIN)));
        let (target_left, target_right) = level::balance_gains(self.params.get(utility::BALANCE));
        self.balance_left.set(target_left);
        self.balance_right.set(target_right);
        self.mid
            .set(level::from_db(self.params.get(utility::MID_TRIM)));
        self.side
            .set(level::from_db(self.params.get(utility::SIDE_TRIM)));

        let frames = block.frames();
        let [left_lane, right_lane] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let gain = self.gain.advance();
            let balance = [self.balance_left.advance(), self.balance_right.advance()];
            let mid_trim = self.mid.advance();
            let side_trim = self.side.advance();
            // ⛔ Skipped when it would be an identity — see the module note.
            // The round trip is exact in real arithmetic and an ulp out in
            // floating point, and an ulp is not "bit identical".
            let matrixing = mid_trim != 1.0 || side_trim != 1.0;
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
                let side = (pair[0] - pair[1]) * 0.5 * side_trim;
                pair = [mid + side, mid - side];
            }

            left_lane[index] = pair[0];
            right_lane[index] = pair[1];
        }

        // ── The width and the mono fold: the studio's core ───────────────
        // ⚠ After the trims, which it commutes with (each only scales the mid
        // or the side); a piece at a time, narrowed and widened.
        if shaping {
            let core = &mut self.core;
            self.lanes.run(left_lane, right_lane, |left, right| {
                core.process(left, right)
            });
        }

        for index in 0..frames {
            let mut pair = [left_lane[index], right_lane[index]];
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

    /// An `Wavelyne Utility` prepared at the gate rate.
    fn utility() -> Box<dyn StockDevice> {
        registry::build("utility", GATE_RATE, 512).expect("stance is built")
    }

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("utility").expect("in the roster");
        for (index, id) in [
            (utility::GAIN, "gain"),
            (utility::BALANCE, "balance"),
            (utility::WIDTH, "width"),
            (utility::MONO_BELOW, "mono_below"),
            (utility::MID_TRIM, "mid_trim"),
            (utility::SIDE_TRIM, "side_trim"),
            (utility::INVERT_L, "invert_l"),
            (utility::INVERT_R, "invert_r"),
            (utility::ROTATE, "rotate"),
            (utility::SWAP, "swap"),
            (utility::DC_FILTER, "dc_filter"),
            (utility::METER_TIME, "meter_time"),
        ] {
            assert_eq!(spec.params[index].id, id, "index {index}");
        }
        assert_eq!(spec.params.len(), 12);
    }

    #[test]
    fn at_its_defaults_utility_is_bit_identical() {
        // ⛔⛔ **THE CLAIM THE WHOLE MODULE IS BUILT AROUND.** Not "close
        // enough" — the same numbers. A utility a producer put on a track to
        // turn it down must not be smearing the phase of everything else with
        // an all-pass nobody asked for.
        let left = sine(220.0, 0.4, 4_096, GATE_RATE);
        let right = sine(3_100.0, 0.3, 4_096, GATE_RATE);
        let mut device = utility();
        let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 64);
        assert_eq!(out_left, left, "the left channel was not passed through");
        assert_eq!(out_right, right, "the right channel was not passed through");
    }

    #[test]
    fn width_at_zero_is_mono_and_at_two_hundred_is_side_only() {
        // ⚠ 16 384 frames, the second half measured: since TASK-411 the width
        // glides as the studio's core glides it (a 10 ms time constant,
        // landing exactly within about 140 ms), so the second half of 8 192
        // frames (85 ms in) was still on its way.
        let left = sine(500.0, 0.5, 16_384, GATE_RATE);
        let right: Vec<f64> = left.iter().map(|sample| -sample).collect();

        // ⚠ An anti-correlated pair is pure side, so folding it to mono is
        // silence — which is the only unambiguous test of a width control.
        let mut device = utility();
        device.set_param(utility::WIDTH, 0.0);
        let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 64);
        // ⚠ The second half, because Width is smoothed: a control dragged from
        // 100 % to 0 slides there over a few blocks rather than stepping, and
        // the slide is the point. Measuring the whole render would be
        // measuring the ramp.
        let peak = out_left[8_192..]
            .iter()
            .chain(out_right[8_192..].iter())
            .fold(0.0_f64, |worst, sample| worst.max(sample.abs()));
        // ⚠ What is claimed is that the side content is gone, and −140 dB is
        // gone by any measure a producer has (the core's glide lands exactly,
        // so it is in fact silence).
        assert!(
            peak < 1e-6,
            "width at 0 % left {peak} of an anti-correlated pair"
        );

        // And at 200 % the side is doubled.
        let mut wide = utility();
        wide.set_param(utility::WIDTH, 200.0);
        let (wide_left, _) = render_stereo(wide.as_mut(), &left, &right, 64);
        let peak = wide_left[8_192..]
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
        // both channels, so folding it must be inaudible. ⛔⛔ Since TASK-411
        // it is stronger than that: the fold is the studio's, which takes the
        // side's lows and never touches the mid, so a centred source comes out
        // as the same samples (to the `f32` the core runs in) — at every probe,
        // the whole render. ⚠ Asked sample by sample rather than through
        // `measure_db_at`, whose DFT over 13.65 cycles of 40 Hz reads an exact
        // pass-through 0.08 dB off.
        for probe in [40.0, 80.0, 110.0, 120.0, 130.0, 200.0, 1_000.0] {
            let mut fresh = utility();
            fresh.set_param(utility::MONO_BELOW, 120.0);
            let input = sine(probe, 0.1, 32_768, GATE_RATE);
            let (out_left, out_right) = render_stereo(fresh.as_mut(), &input, &input, 128);
            let moved = out_left
                .iter()
                .chain(&out_right)
                .zip(input.iter().chain(&input))
                .fold(0.0_f64, |worst, (out, into)| worst.max((out - into).abs()));
            assert!(
                moved < 1e-7,
                "a centred source moved by {moved:e} at {probe} Hz"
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
        let mut device = utility();
        device.set_param(utility::MONO_BELOW, 300.0);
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
            let mut device = utility();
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
            let mut device = utility();
            device.set_param(utility::ROTATE, degrees);
            let db = crate::testing::measure_db_at(device.as_mut(), 1_000.0, GATE_RATE);
            assert!(db.abs() < 0.1, "{degrees}° moved the level by {db:.4} dB");
        }
    }

    #[test]
    fn invert_and_swap_do_what_they_say() {
        let left = sine(300.0, 0.4, 1_024, GATE_RATE);
        let right = sine(900.0, 0.2, 1_024, GATE_RATE);

        let mut swapped = utility();
        swapped.set_param(utility::SWAP, 1.0);
        let (out_left, out_right) = render_stereo(swapped.as_mut(), &left, &right, 64);
        assert_eq!(out_left, right);
        assert_eq!(out_right, left);

        let mut inverted = utility();
        inverted.set_param(utility::INVERT_L, 1.0);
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
        let mut device = utility();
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
        let mut hard = utility();
        hard.set_param(utility::BALANCE, 1.0);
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
        // producer had touched the control, `Wavelyne Utility` never went transparent
        // again. See `a_glide_lands_exactly_on_its_target…` in `devices`.
        let left = sine(1_000.0, 0.5, 48_000, GATE_RATE);
        let right = sine(700.0, 0.3, 48_000, GATE_RATE);
        let mut device = utility();
        device.set_param(utility::WIDTH, 50.0);
        let _ = render_stereo(device.as_mut(), &left[..4_800], &right[..4_800], 480);
        device.set_param(utility::WIDTH, 100.0);
        let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 480);
        assert!(
            out_left[24_000..] == left[24_000..] && out_right[24_000..] == right[24_000..],
            "a width moved to 50 % and back to 100 % was not a bypass again"
        );
    }

    #[test]
    fn silence_in_silence_out() {
        assert!(crate::testing::silence_in_silence_out("utility"));
    }
}
