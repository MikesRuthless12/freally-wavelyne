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
//! range widened to this control's 20–400 Hz (M12's TASK-633: 20 Hz – 22 kHz, and Width to
//! 400 %, a mastering imager's reach); the gain, balance, polarity,
//! rotation, swap, mid and side trims, DC filter and meter are this device's
//! as they were, and the crossover it folded with is gone from here.
//!
//! ## ⛔⛔ The two width algorithms, measured — M12's TASK-633 (TASK-600 (c))
//!
//! ▶ *"One width algorithm, the better kept"* (the owner's answer). The Utility's Width scales
//! the side (`l' = m + w·s`, the studio's `width`); `Wavelyne Width` adds a decorrelated copy of
//! the mid to one side and takes it from the other (`l' = l + d`, `r' = r − d`, the studio's
//! `widen`). Both leave the mono sum where it was. Measured side by side
//! (`the_two_width_algorithms_measured_side_by_side`, the table printed with `--nocapture`), they
//! turn out not to do the same job:
//!
//! - **on a mono source** the scaled side is nothing scaled: 200 % reads a correlation of 1.000,
//!   unchanged; the added copy reads 0.05 — only the copy can widen what has no side;
//! - **on a stereo source** both reach about the same width at 200 %, but the scaled side does
//!   it with each channel's own spectrum untouched (0.00 dB of ripple, nothing smeared), where the
//!   copy combs each channel by several decibels and smears an impulse over milliseconds;
//! - **below 100 %** only the scaled side narrows (0 % is mono); the copy at 0 % is the input.
//!
//! ⛔ So each is kept for the job it is the better at, and each exists ONCE: the side scaled is
//! this device's **Width** (and the mixer's strip width), the added copy is **Spread** here and
//! the whole of `Wavelyne Width` — the one widener, shared, never a second. Spread takes the
//! copy's two flavours (`widen::Flavour`): *Subtle*, the smooth all-pass copy Width runs, and
//! *Coloured*, the comb.
//!
//! ## The order, written down (`the_stages_run_in_the_order_written_down`)
//!
//! Decode (the M/S matrix's) → swap → polarity → gain and balance → phase rotation → mid and side
//! trims → **Width and the mono fold** → **Spread** (after the fold since 2026-12-05: never a
//! widening held back under a split, no live patent) → **Mid Pan and Side Pan** → **Asymmetry** →
//! **Image Rotation** → Encode → the DC filter → the meters. ⚠ Swap stays ahead of polarity and Balance ahead of Width, as
//! they always were, so a project saved before M12 sounds as it did; Asymmetry and Image
//! Rotation, which together lean the image as a balance would, act after the width.

use wavelyne_studio::widen::{Flavour, WidenSettings, Widener, BANDS as WIDEN_BANDS};
use wavelyne_studio::width::{Width, WidthSettings};
use wavelyne_studio::Processor;

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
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
    /// ⛔ M12 (TASK-633), appended: the shared widener's copy, 0–100 %.
    pub(super) const SPREAD: usize = 12;
    /// Which copy Spread adds: Subtle or Coloured.
    pub(super) const SPREAD_STYLE: usize = 13;
    /// Left- and right-leaning sounds moved against each other, ±100 %.
    pub(super) const ASYMMETRY: usize = 14;
    /// The whole image turned, ±45°.
    pub(super) const IMAGE_ROTATION: usize = 15;
    /// The fixed mid/side matrix: Off, Encode or Decode.
    pub(super) const MS_MATRIX: usize = 16;
    /// The mid placed on its own, −1 … 1.
    pub(super) const MID_PAN: usize = 17;
    /// The side placed on its own, −1 … 1.
    pub(super) const SIDE_PAN: usize = 18;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = SIDE_PAN + 1;

    /// ⛔ **The image controls** — what a neutral reset of the image puts back to its default,
    /// leaving Gain, the polarities, Swap, the DC filter, the meter and the matrix alone (the
    /// face's reset, a later task: `balance`, `width`, `mono_below`, `mid_trim`, `side_trim`,
    /// `rotate`, `spread`, `asymmetry`, `image_rotation`, `mid_pan`, `side_pan`), proven a
    /// return to the input by `a_neutral_image_is_the_input_again`.
    #[cfg(test)]
    pub(crate) const IMAGE: [usize; 11] = [
        BALANCE,
        WIDTH,
        MONO_BELOW,
        MID_TRIM,
        SIDE_TRIM,
        ROTATE,
        SPREAD,
        ASYMMETRY,
        IMAGE_ROTATION,
        MID_PAN,
        SIDE_PAN,
    ];
}

/// ⛔ What [`StockDevice::readings`] hands the face, in this order: the left, right, mid and
/// side levels (RMS over the meter's time, dBFS; the face's L/R and M/S meters), then the
/// correlation.
pub(crate) mod reading {
    /// The left channel's level, dBFS.
    pub(crate) const LEFT: usize = 0;
    /// The right's.
    pub(crate) const RIGHT: usize = 1;
    /// The mid's, `(l + r) / 2`.
    pub(crate) const MID: usize = 2;
    /// The side's, `(l − r) / 2`.
    pub(crate) const SIDE: usize = 3;
    /// The correlation, −1 … 1.
    pub(crate) const CORRELATION: usize = 4;
}

/// The floor a level reading stops at, dBFS.
const READING_FLOOR_DB: f64 = -120.0;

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
    /// ⛔ **Spread: the one widener, shared with `Wavelyne Width`** (TASK-633). ⚠ Allocated in
    /// `prepare`; skipped while it adds nothing (`Widener::at_rest`).
    spread: Widener,
    /// Whether the widener ran last block — so one coming back from rest starts from silence
    /// and never replays what its lines held.
    spreading: bool,
    /// Asymmetry, −1 … 1, smoothed.
    asymmetry: Smoothed,
    /// Image Rotation, radians, smoothed.
    image_angle: Smoothed,
    /// Mid Pan and Side Pan, smoothed.
    mid_pan: Smoothed,
    side_pan: Smoothed,
    /// The four levels' running mean squares: left, right, mid, side.
    powers: [f64; 4],
    /// The levels' step per sample (the meter's time).
    power_step: f64,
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
            spread: Widener::new(48_000.0),
            spreading: false,
            asymmetry: Smoothed::glide(0.0),
            image_angle: Smoothed::glide(0.0),
            mid_pan: Smoothed::glide(0.0),
            side_pan: Smoothed::glide(0.0),
            powers: [0.0; 4],
            power_step: 0.0,
        }
    }

    /// ⛔ **What the shared widener is asked for**: every band at Spread's width (100 % is the
    /// widener's 200 %), everything else at the widener's own defaults.
    fn spread_settings(&self) -> WidenSettings {
        let width = self.params.get(utility::SPREAD) / 100.0 * 2.0;
        WidenSettings {
            widths: [width; WIDEN_BANDS],
            ..WidenSettings::default()
        }
    }

    /// Which copy Spread adds.
    fn spread_flavour(&self) -> Flavour {
        if self.params.index_at(utility::SPREAD_STYLE) == 1 {
            Flavour::Comb
        } else {
            Flavour::Smooth
        }
    }

    /// ⛔ **How much side Asymmetry leans into the mid**: ±100 % is ±½, where a hard-left
    /// sound comes out 2 dB louder and a hard-right one 2.5 dB quieter (and the reverse) — a
    /// lean, never a pan.
    fn asymmetry_target(&self) -> f64 {
        self.params.get(utility::ASYMMETRY) / 200.0
    }

    /// The level meters' step per sample, from the meter's time.
    fn power_step_for(seconds: f64, sample_rate: f64) -> f64 {
        1.0 - (-1.0 / (seconds.max(1e-3) * sample_rate.max(1.0))).exp()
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

    /// ⛔ **What the studio's width core is asked for**: the width (0–400 %
    /// as 0–4) and, while the fold is on, its corner (20 Hz – 22 kHz).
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

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        for (slot, power) in [reading::LEFT, reading::RIGHT, reading::MID, reading::SIDE]
            .into_iter()
            .zip(self.powers)
        {
            let db = if power > 1e-14 {
                (10.0 * power.log10()).max(READING_FLOOR_DB)
            } else {
                READING_FLOOR_DB
            };
            #[allow(clippy::cast_possible_truncation)]
            {
                out[slot] = db as f32;
            }
        }
        #[allow(clippy::cast_possible_truncation)]
        {
            out[reading::CORRELATION] = self.last_correlation as f32;
        }
        true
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
        self.power_step = Self::power_step_for(self.meter_seconds, sample_rate);
        self.powers = [0.0; 4];
        self.spread = Widener::new(crate::devices::usable_rate(sample_rate));
        self.spreading = false;
        for glide in [
            &mut self.gain,
            &mut self.balance_left,
            &mut self.balance_right,
            &mut self.mid,
            &mut self.side,
            &mut self.asymmetry,
            &mut self.image_angle,
            &mut self.mid_pan,
            &mut self.side_pan,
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
        let spread = self.spread_settings();
        self.spread.set(&spread);
        self.spread.set_flavour(self.spread_flavour());
        self.spread.settle();
        self.asymmetry.jump(self.asymmetry_target());
        self.image_angle
            .jump(self.params.get(utility::IMAGE_ROTATION).to_radians());
        self.mid_pan.jump(self.params.get(utility::MID_PAN));
        self.side_pan.jump(self.params.get(utility::SIDE_PAN));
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
        self.spread.reset();
        self.meter = Correlation::new(self.meter_seconds, self.sample_rate);
        self.last_correlation = 0.0;
        self.powers = [0.0; 4];
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let matrix = self.params.index_at(utility::MS_MATRIX);
        let frames = block.frames();
        // ⛔ **Decode first**: the pair arrives as mid (left) and side (right) from an earlier
        // Encode, and everything below works on the stereo it was. `l = m + s`, `r = m − s`
        // undoes Encode's halving exactly.
        if matrix == 2 {
            let [left, right] = &mut block.lanes;
            for (l, r) in left.iter_mut().zip(right.iter_mut()).take(frames) {
                let (mid, side) = (*l, *r);
                *l = mid + side;
                *r = mid - side;
            }
        }
        self.process_image(block);
        let [left_lane, right_lane] = &mut block.lanes;
        // ⛔ **Encode last**, halved so it cannot clip (`|m|, |s| ≤ max(|l|, |r|)`).
        if matrix == 1 {
            for (l, r) in left_lane.iter_mut().zip(right_lane.iter_mut()).take(frames) {
                let (left, right) = (*l, *r);
                *l = (left + right) * 0.5;
                *r = (left - right) * 0.5;
            }
        }
        let blocking = self.params.on(utility::DC_FILTER);
        let k = self.power_step;
        for index in 0..frames {
            let mut pair = [left_lane[index], right_lane[index]];
            if blocking {
                for (sample, blocker) in pair.iter_mut().zip(self.blockers.iter_mut()) {
                    *sample = blocker.process(*sample);
                }
            }
            self.meter.push(pair[0], pair[1]);
            let mid = 0.5 * (pair[0] + pair[1]);
            let side = 0.5 * (pair[0] - pair[1]);
            for (power, value) in self.powers.iter_mut().zip([pair[0], pair[1], mid, side]) {
                *power = crate::filter::flush_denormal(k.mul_add(value * value - *power, *power));
            }
            left_lane[index] = pair[0];
            right_lane[index] = pair[1];
        }
        // ⚠ Once per block. The meter is a display and a display updated per
        // sample is a display nobody can read.
        self.last_correlation = self.meter.value();
    }
}

impl Utility {
    /// ⛔ **Everything between the matrix's two ends**, in the order the module note writes
    /// down.
    fn process_image(&mut self, block: &mut Block<'_>) {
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
        // ⛔ The width and the fold are the core's (TASK-411): set once a block,
        // glided and cross-faded by it, and the whole stage skipped while it is
        // at rest — so the lanes are never narrowed for a stage doing nothing.
        let settings = self.core_settings();
        self.core.set(&settings);
        let shaping = !self.core.bypassed();
        // ⛔ Spread: the shared widener, glided by itself, skipped while it adds nothing.
        let spread = self.spread_settings();
        self.spread.set(&spread);
        self.spread.set_flavour(self.spread_flavour());
        let spreading = !self.spread.at_rest();
        if spreading && !self.spreading {
            // ▶ Back from rest: its lines still hold what it last widened (`Wavelyne Width`'s
            // Power found this, red first) — empty them so nothing old is replayed.
            self.spread.reset();
        }
        self.spreading = spreading;
        self.asymmetry.set(self.asymmetry_target());
        self.image_angle
            .set(self.params.get(utility::IMAGE_ROTATION).to_radians());
        self.mid_pan.set(self.params.get(utility::MID_PAN));
        self.side_pan.set(self.params.get(utility::SIDE_PAN));

        let seconds = self.params.get(utility::METER_TIME) / 1_000.0;
        if (seconds - self.meter_seconds).abs() > f64::EPSILON {
            self.meter_seconds = seconds;
            // ⚠ A new meter, not a re-poled one: the running means it holds
            // were averaged over a different window and blending the two
            // would make the reading depend on when the knob was moved.
            self.meter = Correlation::new(seconds, self.sample_rate);
            self.power_step = Self::power_step_for(seconds, self.sample_rate);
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

        // ── Spread: the shared widener's copy, after the fold ────────────
        // ⛔⛔ **After the width and the mono fold, never before** (the owner, 2026-12-05: no live
        // patent in any app). Spread ahead of a fold at, say, 800 Hz left everything over the
        // corner decorrelated and nothing under it — the widening only above a split between
        // 300 Hz and 3 kHz that US 8,391,498 B2 claims. After it, Spread's copy reaches every
        // band alike, the folded low end with the rest: Width at 0 % makes the mono, and Spread
        // widens that mono whole.
        if spreading {
            self.spread
                .process(&mut left_lane[..frames], &mut right_lane[..frames]);
        }

        // ── Mid Pan and Side Pan, Asymmetry, then Image Rotation: after the width ──
        // ⛔ Each skipped while it rests on nothing, so the defaults stay bit for bit.
        if !(self.mid_pan.rests_at(0.0) && self.side_pan.rests_at(0.0)) {
            for index in 0..frames {
                // ⚠ The balance law on each: unity at centre, one side taken down.
                let (mid_left, mid_right) = level::balance_gains(self.mid_pan.advance());
                let (side_left, side_right) = level::balance_gains(self.side_pan.advance());
                let (l, r) = (left_lane[index], right_lane[index]);
                let mid = 0.5 * (l + r);
                let side = 0.5 * (l - r);
                left_lane[index] = mid.mul_add(mid_left, side * side_left);
                right_lane[index] = mid.mul_add(mid_right, -side * side_right);
            }
        }
        if !self.asymmetry.rests_at(0.0) {
            for index in 0..frames {
                let a = self.asymmetry.advance();
                let (l, r) = (left_lane[index], right_lane[index]);
                // ⚠ The side leant into the mid: a centre sound (no side) is untouched, a
                // left-leaning one grows as a right-leaning one shrinks, and the mono sum
                // `2m + 2a·s` hears it too.
                let mid = 0.5 * (l + r) + a * 0.5 * (l - r);
                let side = 0.5 * (l - r);
                left_lane[index] = mid + side;
                right_lane[index] = mid - side;
            }
        }
        if !self.image_angle.rests_at(0.0) {
            for index in 0..frames {
                let (sin, cos) = self.image_angle.advance().sin_cos();
                let (l, r) = (left_lane[index], right_lane[index]);
                // ⛔ A rotation of the (l, r) pair: its power `l² + r²` kept, a centre sound
                // turned toward the right for a positive angle (all the way at +45°).
                left_lane[index] = cos.mul_add(l, -sin * r);
                right_lane[index] = sin.mul_add(l, cos * r);
            }
        }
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
            (utility::SPREAD, "spread"),
            (utility::SPREAD_STYLE, "spread_style"),
            (utility::ASYMMETRY, "asymmetry"),
            (utility::IMAGE_ROTATION, "image_rotation"),
            (utility::MS_MATRIX, "ms_matrix"),
            (utility::MID_PAN, "mid_pan"),
            (utility::SIDE_PAN, "side_pan"),
        ] {
            assert_eq!(spec.params[index].id, id, "index {index}");
        }
        assert_eq!(spec.params.len(), utility::COUNT);
    }

    /// ⛔ **Mid Pan and Side Pan place each on its own**: a centred sound panned hard right by
    /// Mid Pan leaves the left; a pure side panned hard left by Side Pan leaves the right; and
    /// each leaves the other alone.
    #[test]
    fn the_mid_and_the_side_pan_on_their_own() {
        let n = 8_192;
        let x = sine(400.0, 0.4, n, GATE_RATE);
        let inverted: Vec<f64> = x.iter().map(|s| -s).collect();
        let run = |controls: &[(usize, f64)], l: &[f64], r: &[f64]| {
            let mut device =
                registry::build_with("utility", controls, GATE_RATE, 512).expect("it builds");
            render_stereo(device.as_mut(), l, r, 256)
        };
        let (l, r) = run(&[(utility::MID_PAN, 1.0)], &x, &x);
        assert!(
            l.iter().all(|s| s.abs() < 1e-12),
            "the mid stayed on the left"
        );
        assert!(
            r.iter().zip(&x).all(|(a, b)| (a - b).abs() < 1e-12),
            "the mid moved on the right"
        );
        let (l, r) = run(&[(utility::SIDE_PAN, -1.0)], &x, &inverted);
        assert!(
            r.iter().all(|s| s.abs() < 1e-12),
            "the side stayed on the right"
        );
        assert!(
            l.iter().zip(&x).all(|(a, b)| (a - b).abs() < 1e-12),
            "the side moved on the left"
        );
        // Each alone: Side Pan leaves a centred sound where it was.
        let (l, r) = run(&[(utility::SIDE_PAN, 1.0)], &x, &x);
        assert!(l
            .iter()
            .chain(&r)
            .zip(x.iter().chain(&x))
            .all(|(a, b)| (a - b).abs() < 1e-12));
    }

    // ── M12's TASK-633 ───────────────────────────────────────────────────

    /// Seeded noise, −0.5 … 0.5.
    fn noise(seed: u64, n: usize) -> Vec<f64> {
        let mut dice = crate::rng::stream(seed, "tests/utility");
        (0..n).map(|_| 0.5 * dice.bipolar()).collect()
    }

    /// Pearson's correlation without the mean, as every meter here reads it.
    fn correlation_of(l: &[f64], r: &[f64]) -> f64 {
        let (mut lr, mut ll, mut rr) = (0.0, 0.0, 0.0);
        for (a, b) in l.iter().zip(r) {
            lr += a * b;
            ll += a * a;
            rr += b * b;
        }
        lr / (ll * rr).sqrt().max(f64::MIN_POSITIVE)
    }

    /// A stereo noise whose two channels correlate by about `rho`.
    fn correlated_noise(rho: f64, n: usize) -> (Vec<f64>, Vec<f64>) {
        // ⚠ A shared part and two private ones: `ρ = c² / (c² + p²)` with c² + p² = 1.
        let shared = noise(101, n);
        let (a, b) = (noise(102, n), noise(103, n));
        let c = rho.sqrt();
        let p = (1.0 - rho).sqrt();
        let left = shared.iter().zip(&a).map(|(s, x)| c * s + p * x).collect();
        let right = shared.iter().zip(&b).map(|(s, x)| c * s + p * x).collect();
        (left, right)
    }

    /// Which width algorithm a measurement runs.
    #[derive(Clone, Copy, Debug)]
    enum Algorithm {
        /// The Utility's Width: the side scaled (`wavelyne_studio::width`).
        SideScaled,
        /// `Wavelyne Width`'s: a decorrelated copy added (`wavelyne_studio::widen`).
        CopyAdded,
    }

    /// `left` and `right` through one algorithm at `width` (0 … 2), in 300-frame blocks.
    fn through(
        algorithm: Algorithm,
        width: f64,
        left: &[f64],
        right: &[f64],
    ) -> (Vec<f64>, Vec<f64>) {
        let (mut l, mut r) = (left.to_vec(), right.to_vec());
        match algorithm {
            Algorithm::SideScaled => {
                let mut core = Width::new(48_000.0, 512);
                #[allow(clippy::cast_possible_truncation)]
                core.set(&WidthSettings {
                    width: width as f32,
                    ..WidthSettings::default()
                });
                core.reset();
                let mut lanes = Narrowed::new();
                for (a, b) in l.chunks_mut(300).zip(r.chunks_mut(300)) {
                    lanes.run(a, b, |x, y| core.process(x, y));
                }
            }
            Algorithm::CopyAdded => {
                let mut widener = Widener::new(48_000.0);
                widener.set(&WidenSettings {
                    widths: [width; WIDEN_BANDS],
                    ..WidenSettings::default()
                });
                widener.settle();
                for (a, b) in l.chunks_mut(300).zip(r.chunks_mut(300)) {
                    widener.process(a, b);
                }
            }
        }
        (l, r)
    }

    /// What one algorithm measured at one width.
    #[derive(Debug)]
    struct Measured {
        /// The worst `(L+R)` out against `(L+R)` in on a stereo noise, dB.
        mono_sum_error_db: f64,
        /// The output's correlation on a mono noise.
        mono_source: f64,
        /// The output's correlation on a noise correlating 0.5.
        stereo_source: f64,
        /// One channel's response to a mono impulse, its ripple across 100 Hz – 10 kHz, dB.
        ripple_db: f64,
        /// How much of that impulse response's energy comes after its first millisecond.
        smeared: f64,
    }

    fn measure(algorithm: Algorithm, width: f64) -> Measured {
        let n = 96_000;
        let tail = n / 2..n;
        let (sl, sr) = (noise(11, n), noise(12, n));
        let (l, r) = through(algorithm, width, &sl, &sr);
        let worst = l
            .iter()
            .zip(&r)
            .zip(sl.iter().zip(&sr))
            .map(|((a, b), (c, d))| ((a + b) - (c + d)).abs())
            .fold(0.0_f64, f64::max);
        let mono = noise(13, n);
        let (ml, mr) = through(algorithm, width, &mono, &mono);
        let (cl, cr) = correlated_noise(0.5, n);
        let (ol, or) = through(algorithm, width, &cl, &cr);
        let mut impulse = vec![0.0; 8_192];
        impulse[0] = 1.0;
        let (il, _) = through(algorithm, width, &impulse, &impulse);
        let probes: Vec<f64> = (0..40)
            .map(|i| 100.0 * 100f64.powf(f64::from(i) / 39.0))
            .collect();
        let response: Vec<f64> = probes
            .iter()
            .map(|hz| {
                let (mut re, mut im) = (0.0, 0.0);
                for (k, x) in il.iter().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let phase = core::f64::consts::TAU * hz * k as f64 / 48_000.0;
                    re += x * phase.cos();
                    im -= x * phase.sin();
                }
                20.0 * re.hypot(im).max(1e-12).log10()
            })
            .collect();
        let hi = response.iter().copied().fold(f64::MIN, f64::max);
        let lo = response.iter().copied().fold(f64::MAX, f64::min);
        let total: f64 = il.iter().map(|x| x * x).sum();
        let late: f64 = il[48..].iter().map(|x| x * x).sum();
        Measured {
            mono_sum_error_db: 20.0 * worst.max(1e-300).log10(),
            mono_source: correlation_of(&ml[tail.clone()], &mr[tail.clone()]),
            stereo_source: correlation_of(&ol[tail.clone()], &or[tail]),
            ripple_db: hi - lo,
            smeared: late / total.max(f64::MIN_POSITIVE),
        }
    }

    /// ⛔⛔ **TASK-633's measurement: the Utility's width and `Wavelyne Width`'s, side by
    /// side** (TASK-600 (c): *"one width algorithm, the better kept"*). The table prints with
    /// `--nocapture`; the assertions are the facts the decision rests on (the module note).
    #[test]
    fn the_two_width_algorithms_measured_side_by_side() {
        println!("algorithm     width  mono-sum dB  mono src  stereo src(0.5)  ripple dB  smeared");
        let mut table = Vec::new();
        for algorithm in [Algorithm::SideScaled, Algorithm::CopyAdded] {
            for width in [0.0, 1.0, 1.5, 2.0] {
                let m = measure(algorithm, width);
                println!(
                    "{:<12} {:>5.0} %  {:>10.1}  {:>8.3}  {:>15.3}  {:>9.2}  {:>7.4}",
                    format!("{algorithm:?}"),
                    width * 100.0,
                    m.mono_sum_error_db,
                    m.mono_source,
                    m.stereo_source,
                    m.ripple_db,
                    m.smeared
                );
                table.push((algorithm, width, m));
            }
        }
        let at = |algorithm: &str, width: f64| {
            table
                .iter()
                .find(|(a, w, _)| format!("{a:?}") == algorithm && (*w - width).abs() < 1e-9)
                .map(|(_, _, m)| m)
                .expect("measured")
        };
        // Both keep the mono sum, at every width.
        for (_, width, m) in &table {
            assert!(m.mono_sum_error_db < -120.0, "{width}: {m:?}");
        }
        // ⛔ A mono source: only the copy widens it.
        assert!(at("SideScaled", 2.0).mono_source > 0.999);
        assert!(at("CopyAdded", 2.0).mono_source < 0.1);
        // ⛔ Below 100 %: only the scaled side narrows (0 % is mono); the copy at 0 % is the input.
        assert!(at("SideScaled", 0.0).stereo_source > 0.999);
        assert!((at("CopyAdded", 0.0).stereo_source - 0.5).abs() < 0.05);
        // On a stereo source both reach about the same width at 200 %…
        assert!(
            (at("SideScaled", 2.0).stereo_source - at("CopyAdded", 2.0).stereo_source).abs() < 0.15
        );
        // ⛔ …but the scaled side leaves each channel's own spectrum and timing alone, and the
        // copy does not.
        assert!(at("SideScaled", 2.0).ripple_db < 0.01);
        assert!(at("SideScaled", 2.0).smeared < 1e-12);
        assert!(at("CopyAdded", 2.0).ripple_db > 3.0);
        assert!(at("CopyAdded", 2.0).smeared > 0.05);
    }

    /// ⛔ **Spread widens what has no side, and the mono sum stays the input's** — a mono noise
    /// at 100 % shares nothing between the channels, in both styles.
    #[test]
    fn spread_widens_a_mono_source_and_keeps_its_mono_sum() {
        let n = 96_000;
        let mono = noise(21, n);
        for style in [0.0, 1.0] {
            let spec = registry::find("utility").expect("on the roster");
            let mut device = registry::build_with(
                "utility",
                &[(utility::SPREAD, 100.0), (utility::SPREAD_STYLE, style)],
                GATE_RATE,
                512,
            )
            .expect("it builds");
            assert_eq!(spec.params.len(), utility::COUNT);
            let (l, r) = render_stereo(device.as_mut(), &mono, &mono, 300);
            let c = correlation_of(&l[48_000..], &r[48_000..]);
            assert!(
                c.abs() < 0.1,
                "style {style}: a mono noise at 100 % reads {c:.3}"
            );
            let worst = l
                .iter()
                .zip(&r)
                .zip(&mono)
                .map(|((a, b), m)| ((a + b) - 2.0 * m).abs())
                .fold(0.0_f64, f64::max);
            assert!(
                worst < 1e-9,
                "style {style}: the mono sum moved by {worst:e}"
            );
        }
    }

    /// ⛔ Spread moved and moved back is a bypass again, to the bit — and coming back on it
    /// widens what plays now, never what its lines held.
    #[test]
    fn a_spread_moved_and_moved_back_is_bit_exact_again() {
        let left = sine(1_000.0, 0.5, 48_000, GATE_RATE);
        let right = sine(700.0, 0.3, 48_000, GATE_RATE);
        let mut device = utility();
        device.set_param(utility::SPREAD, 60.0);
        let _ = render_stereo(device.as_mut(), &left[..4_800], &right[..4_800], 480);
        device.set_param(utility::SPREAD, 0.0);
        let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 480);
        assert!(
            out_left[24_000..] == left[24_000..] && out_right[24_000..] == right[24_000..],
            "Spread moved to 60 % and back to 0 was not a bypass again"
        );
    }

    /// ⛔ **Asymmetry leaves the centre where it is** and leans the sides against each other:
    /// a hard-left sound up about 2 dB and a hard-right one down about 2.5 dB at +100 %.
    #[test]
    fn asymmetry_leaves_the_centre_and_leans_the_sides() {
        let n = 16_384;
        let x = sine(500.0, 0.4, n, GATE_RATE);
        let quiet = vec![0.0; n];
        let peak = |v: &[f64]| v[n / 2..].iter().fold(0.0_f64, |m, s| m.max(s.abs()));
        let run = |l: &[f64], r: &[f64]| {
            let mut device =
                registry::build_with("utility", &[(utility::ASYMMETRY, 100.0)], GATE_RATE, 512)
                    .expect("it builds");
            render_stereo(device.as_mut(), l, r, 256)
        };
        let (cl, cr) = run(&x, &x);
        assert!(
            cl.iter().zip(&x).all(|(a, b)| (a - b).abs() < 1e-12)
                && cr.iter().zip(&x).all(|(a, b)| (a - b).abs() < 1e-12),
            "a centre sound moved"
        );
        let (ll, _) = run(&x, &quiet);
        let (_, rr) = run(&quiet, &x);
        let left_db = 20.0 * (peak(&ll) / 0.4).log10();
        let right_db = 20.0 * (peak(&rr) / 0.4).log10();
        assert!(
            (left_db - 1.94).abs() < 0.05,
            "hard left moved {left_db:.2} dB"
        );
        assert!(
            (right_db - -2.5).abs() < 0.05,
            "hard right moved {right_db:.2} dB"
        );
    }

    /// ⛔ **Image Rotation turns the image and keeps its power**: a centre sound at +45° is all
    /// in the right channel, `l² + r²` the same.
    #[test]
    fn image_rotation_turns_the_image_and_keeps_its_power() {
        let n = 16_384;
        let x = sine(700.0, 0.3, n, GATE_RATE);
        let mut device = registry::build_with(
            "utility",
            &[(utility::IMAGE_ROTATION, 45.0)],
            GATE_RATE,
            512,
        )
        .expect("it builds");
        let (l, r) = render_stereo(device.as_mut(), &x, &x, 256);
        for i in n / 2..n {
            assert!(l[i].abs() < 1e-12, "the left kept {} at {i}", l[i]);
            let power_in = 2.0 * x[i] * x[i];
            assert!((r[i] * r[i] - power_in).abs() < 1e-12, "power moved at {i}");
        }
        // And a stereo pair's own power is kept at any angle.
        let (a, b) = (noise(31, n), noise(32, n));
        let mut turned = registry::build_with(
            "utility",
            &[(utility::IMAGE_ROTATION, -20.0)],
            GATE_RATE,
            512,
        )
        .expect("it builds");
        let (l, r) = render_stereo(turned.as_mut(), &a, &b, 256);
        for i in 0..n {
            let into = a[i] * a[i] + b[i] * b[i];
            let out = l[i] * l[i] + r[i] * r[i];
            assert!((into - out).abs() < 1e-12, "power moved at {i}");
        }
    }

    /// ⛔ **The order the module note writes down**, each link proven by a pair whose answer
    /// depends on it.
    #[test]
    fn the_stages_run_in_the_order_written_down() {
        let n = 16_384;
        let tail = n / 2..n;
        let (a, b) = (noise(41, n), noise(42, n));
        // ⛔ Spread after Width and the fold (no live patent, 2026-12-05): Width at 0 % makes
        // the mono, and Spread widens it, its copy reaching the folded low end too.
        let mut device = registry::build_with(
            "utility",
            &[(utility::SPREAD, 100.0), (utility::WIDTH, 0.0)],
            GATE_RATE,
            512,
        )
        .expect("it builds");
        let (l, r) = render_stereo(device.as_mut(), &a, &b, 256);
        assert!(
            l[tail.clone()]
                .iter()
                .zip(&r[tail.clone()])
                .any(|(x, y)| (x - y).abs() > 1e-3),
            "Width at 0 % then Spread came out mono: Spread ran before the width"
        );
        // ⛔ And a fold at 800 Hz holds nothing back from Spread: under the corner, the copy
        // still widens what the fold made mono.
        let mut folded = registry::build_with(
            "utility",
            &[(utility::SPREAD, 100.0), (utility::MONO_BELOW, 800.0)],
            GATE_RATE,
            512,
        )
        .expect("it builds");
        let low = sine(200.0, 0.5, n, GATE_RATE);
        let (l, r) = render_stereo(folded.as_mut(), &low, &low, 256);
        let (mut lr, mut ll, mut rr) = (0.0, 0.0, 0.0);
        for (x, y) in l[tail.clone()].iter().zip(&r[tail.clone()]) {
            lr += x * y;
            ll += x * x;
            rr += y * y;
        }
        let correlation = lr / (ll * rr).sqrt();
        assert!(
            correlation < 0.9,
            "a 200 Hz tone under an 800 Hz fold came out unwidened ({correlation:.3})"
        );
        // Image Rotation after Width: the mono Width makes is then turned to the right.
        let mut device = registry::build_with(
            "utility",
            &[(utility::IMAGE_ROTATION, 45.0), (utility::WIDTH, 0.0)],
            GATE_RATE,
            512,
        )
        .expect("it builds");
        let (l, _) = render_stereo(device.as_mut(), &a, &b, 256);
        assert!(
            l[tail.clone()].iter().all(|x| x.abs() < 1e-6),
            "the rotation was undone by the width: it ran before it"
        );
        // Decode before Swap, Encode after everything.
        let mut device = registry::build_with(
            "utility",
            &[(utility::MS_MATRIX, 2.0), (utility::SWAP, 1.0)],
            GATE_RATE,
            512,
        )
        .expect("it builds");
        let (l, r) = render_stereo(device.as_mut(), &a, &b, 256);
        for i in 0..n {
            // (m, s) decoded is (m + s, m − s), then swapped.
            assert!((l[i] - (a[i] - b[i])).abs() < 1e-12, "left at {i}");
            assert!((r[i] - (a[i] + b[i])).abs() < 1e-12, "right at {i}");
        }
        let mut device = registry::build_with(
            "utility",
            &[(utility::MS_MATRIX, 1.0), (utility::GAIN, 6.0)],
            GATE_RATE,
            512,
        )
        .expect("it builds");
        let (l, r) = render_stereo(device.as_mut(), &a, &b, 256);
        let g = level::from_db(6.0);
        for i in 0..n {
            assert!((l[i] - g * (a[i] + b[i]) * 0.5).abs() < 1e-12, "mid at {i}");
            assert!(
                (r[i] - g * (a[i] - b[i]) * 0.5).abs() < 1e-12,
                "side at {i}"
            );
        }
    }

    /// ⛔ **Encode then Decode is the input** — two Utilities either side of mid/side work.
    #[test]
    fn encode_then_decode_is_the_input() {
        let n = 8_192;
        let (a, b) = (noise(51, n), noise(52, n));
        let mut encode =
            registry::build_with("utility", &[(utility::MS_MATRIX, 1.0)], GATE_RATE, 512)
                .expect("it builds");
        let mut decode =
            registry::build_with("utility", &[(utility::MS_MATRIX, 2.0)], GATE_RATE, 512)
                .expect("it builds");
        let (m, s) = render_stereo(encode.as_mut(), &a, &b, 256);
        assert!(
            m.iter().chain(&s).all(|x| x.abs() <= 0.5 + 1e-12),
            "the encoder can clip: a sample passed the input's own peak"
        );
        let (l, r) = render_stereo(decode.as_mut(), &m, &s, 256);
        for i in 0..n {
            assert!(
                (l[i] - a[i]).abs() < 1e-15 && (r[i] - b[i]).abs() < 1e-15,
                "at {i}"
            );
        }
    }

    /// ⛔ **A neutral image is the input again** — every image control back at its default
    /// (`utility::IMAGE`, the face's reset) leaves only Gain, the polarities and Swap.
    #[test]
    fn a_neutral_image_is_the_input_again() {
        let spec = registry::find("utility").expect("on the roster");
        let n = 8_192;
        let (a, b) = (noise(61, n), noise(62, n));
        let kept = [
            (utility::GAIN, -3.0),
            (utility::INVERT_L, 1.0),
            (utility::SWAP, 1.0),
        ];
        let mut device = registry::build_with("utility", &kept, GATE_RATE, 512).expect("built");
        for index in utility::IMAGE {
            let param = &spec.params[index];
            device.set_param(index, param.max);
        }
        let _ = render_stereo(device.as_mut(), &a, &b, 256);
        for index in utility::IMAGE {
            device.set_param(index, spec.params[index].default);
        }
        device.settle();
        device.reset();
        let (l, r) = render_stereo(device.as_mut(), &a, &b, 256);
        let mut plain = registry::build_with("utility", &kept, GATE_RATE, 512).expect("built");
        let (pl, pr) = render_stereo(plain.as_mut(), &a, &b, 256);
        assert_eq!(l, pl, "the left is not the plain Utility's");
        assert_eq!(r, pr, "the right is not the plain Utility's");
        for (index, value) in kept {
            assert_eq!(
                device.param(index),
                value,
                "the reset moved {}",
                spec.params[index].id
            );
        }
    }

    /// ⛔ The face's L/R and M/S meters: a sine on the left alone reads its level on the left,
    /// the floor on the right, and half of it on both the mid and the side.
    #[test]
    fn the_readings_meter_left_right_mid_and_side() {
        let x = sine(1_000.0, 0.5, 48_000, GATE_RATE);
        let quiet = vec![0.0; 48_000];
        // ⚠ A 50 ms meter, settled to the last hundredth of a decibel inside the second.
        let mut device =
            registry::build_with("utility", &[(utility::METER_TIME, 50.0)], GATE_RATE, 512)
                .expect("it builds");
        let _ = render_stereo(device.as_mut(), &x, &quiet, 480);
        let mut out = [0.0_f32; READINGS];
        assert!(device.readings(&mut out));
        let rms_db = |amplitude: f64| 20.0 * (amplitude / 2f64.sqrt()).log10();
        assert!(
            (f64::from(out[reading::LEFT]) - rms_db(0.5)).abs() < 0.1,
            "{out:?}"
        );
        assert!(
            f64::from(out[reading::RIGHT]) <= READING_FLOOR_DB + 1e-6,
            "{out:?}"
        );
        assert!(
            (f64::from(out[reading::MID]) - rms_db(0.25)).abs() < 0.1,
            "{out:?}"
        );
        assert!(
            (f64::from(out[reading::SIDE]) - rms_db(0.25)).abs() < 0.1,
            "{out:?}"
        );
        assert!(out[reading::CORRELATION].abs() < 0.05, "{out:?}");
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

        // ⛔ M12 (TASK-633): and at 400 %, four times over.
        let mut widest = utility();
        widest.set_param(utility::WIDTH, 400.0);
        let (widest_left, _) = render_stereo(widest.as_mut(), &left, &right, 64);
        let peak = widest_left[8_192..]
            .iter()
            .fold(0.0_f64, |worst, sample| worst.max(sample.abs()));
        assert!(
            (peak - 2.0).abs() < 0.02,
            "width at 400 % gave a peak of {peak}"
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

    /// ⛔ **M12 (TASK-633): the fold anywhere in the band**, a mastering imager's 20 Hz – 22 kHz
    /// (it stopped at 400 Hz before): a 1 kHz side under a 4 kHz fold is gone, and so under the
    /// top of the band (designed below Nyquist, finite); over a 250 Hz fold it is kept.
    #[test]
    fn the_mono_fold_reaches_anywhere_in_the_band() {
        let tone = sine(1_000.0, 0.5, 16_384, GATE_RATE);
        let inverted: Vec<f64> = tone.iter().map(|sample| -sample).collect();
        let peak_at = |corner: f64| {
            let mut device = utility();
            device.set_param(utility::MONO_BELOW, corner);
            let (l, r) = render_stereo(device.as_mut(), &tone, &inverted, 64);
            assert!(l.iter().chain(&r).all(|sample| sample.is_finite()));
            l[8_192..]
                .iter()
                .fold(0.0_f64, |worst, sample| worst.max(sample.abs()))
        };
        let under = peak_at(4_000.0);
        assert!(
            under < 0.02,
            "1 kHz out of phase survived a 4 kHz fold at {under}"
        );
        let top = peak_at(22_000.0);
        assert!(
            top < 0.02,
            "1 kHz out of phase survived the top fold at {top}"
        );
        let over = peak_at(250.0);
        assert!(
            (over - 0.5).abs() < 0.02,
            "a 1 kHz side over a 250 Hz fold read {over}"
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
