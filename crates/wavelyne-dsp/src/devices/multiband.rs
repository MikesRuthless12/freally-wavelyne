//! `Wavelyne Multiband` — the four-band multiband dynamics processor.
//!
//! ## ⛔ The crossover tree, and the all-pass corrections that make it sum
//!
//! Three Linkwitz-Riley crossovers make four bands, and they are **cascaded**:
//! the first splits low from everything else, the second splits that remainder,
//! the third splits what is left of it.
//!
//! ```text
//!            ┌─ low ─────── AP(f2) ── AP(f3) ──▶ band 1
//!   in ─ f1 ─┤
//!            └─ rest ─ f2 ─┬─ mid ── AP(f3) ───▶ band 2
//!                          │
//!                          └ rest ─ f3 ─┬────────▶ band 3
//!                                       └────────▶ band 4
//! ```
//!
//! ⛔ **The `AP(…)` boxes are not optional and they are not a refinement.** A
//! Linkwitz-Riley crossover's two halves sum all-pass — not flat, *all-pass*:
//! the magnitude is unity everywhere and the phase turns. Band 1 went through
//! one crossover; bands 3 and 4 went through three. Summing them without
//! putting bands 1 and 2 through the *phase* of the crossovers they skipped
//! gives a comb filter with notches in the crossover regions, which is exactly
//! the defect a multiband processor exists to avoid.
//!
//! ⚠ An all-pass here is one more `LinkwitzRiley` at the same corner with its
//! two halves added back together — the identity `low + high = all-pass` used
//! deliberately rather than as a spare part.
//!
//! ## ⚠ The honest limit, per § 5
//!
//! § 2 asks for **LR4 or a 4096-tap linear-phase** crossover, and for the sum
//! to hold **±0.01 dB and ±0.5°** across every crossover region with the
//! linear-phase mode reporting exactly 2048 samples of latency.
//!
//! ⛔ **What is built is the LR4 path, and there is no Filter Mode selector**
//! — because a selector with one working position is the control-less feature
//! this project has now found five of. The magnitude criterion is met and gated
//! (`unity_bands_sum_flat`). ⛔ **The ±0.5° criterion is NOT met and cannot be
//! by an LR4 tree**, which is all-pass by construction: it is the linear-phase
//! mode's acceptance, and the linear-phase mode is not here. Said out loud
//! rather than left for a producer to find with a phase meter.
//!
//! ## ⛔ One detector per band, both channels — the same rule `dynamics/mod.rs` has
//!
//! Two independent compressors on a stereo pair move the image every time one
//! side is louder. So each band's detector is fed the louder of the two
//! channels and its gain is applied to both. What is per channel is only the
//! filter state, which is memory rather than measurement.

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::dynamics::gain_reduction_db;
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::LinkwitzRiley;
use crate::level;

/// How many bands `Wavelyne Multiband` has.
pub(crate) const BANDS: usize = 4;
/// How many crossovers that takes. ⚠ One fewer than the bands, always.
const CROSSOVERS: usize = BANDS - 1;
/// How many controls each band has.
const PER_BAND: usize = 7;
/// How many second-order pairs each crossover uses. ⚠ 2 is LR4.
const SECTIONS: usize = 2;

/// ⛔ **How far below the threshold upward compression keeps working.**
///
/// ▶ **An upward compressor with no floor is a noise amplifier.** The gain it
/// applies grows as the signal falls, so the quietest thing in the band — the
/// room, the hiss, the tail of the reverb — gets the most boost of anything.
/// Below `threshold − UPWARD_RANGE_DB` the boost stops growing, which is what
/// every upward compressor that is usable on a real mix does.
const UPWARD_RANGE_DB: f64 = 40.0;

/// The knee every band shares, in decibels.
///
/// ⚠ Fixed rather than a control. Four knee knobs on a panel that already has
/// twenty-eight is four controls nobody will find, and the curve is
/// [`gain_reduction_db`] — the same one all six devices in `dynamics/` use,
/// so a band at 4:1 means what `Wavelyne Compressor` at 4:1 means.
const KNEE_DB: f64 = 6.0;

/// ⛔ **The smallest ratio between two crossovers.**
///
/// ⚠ Crossovers that cross would give bands in the wrong order and a tree that
/// subtracts from itself. Clamped rather than refused: a producer dragging
/// crossover 2 down past crossover 1 should feel it stop, not have the device
/// go silent.
const MIN_SPREAD: f64 = 1.05;

/// `Wavelyne Multiband`'s global control indices. ⚠ The per-band ones are computed — see
/// [`band_base`].
mod multiband_device {
    /// The first crossover.
    pub(super) const CROSSOVER_1: usize = 0;
    /// The second.
    pub(super) const CROSSOVER_2: usize = 1;
    /// The third.
    pub(super) const CROSSOVER_3: usize = 2;
    /// Where the per-band blocks start.
    pub(super) const FIRST_BAND: usize = 3;
    /// Dry/wet.
    pub(super) const MIX: usize = FIRST_BAND + super::BANDS * super::PER_BAND;
    /// Output trim.
    pub(super) const OUTPUT: usize = MIX + 1;
    /// How many controls `Wavelyne Multiband` has in all, from the index arithmetic.
    ///
    /// ⚠ **Test-only, and that is the point.** Nothing in `process` needs a
    /// count — the roster is the count. It exists so
    /// `the_control_indices_name_the_controls_the_registry_has` can hold the
    /// roster and the arithmetic to each other, which is the whole reason the
    /// per-band offsets are computed rather than written out thirty-three times.
    #[cfg(test)]
    pub(super) const COUNT: usize = OUTPUT + 1;
}

/// The offsets within one band's block, in panel order.
mod band {
    /// Where it starts working.
    pub(super) const THRESHOLD: usize = 0;
    /// How hard it holds above the threshold.
    pub(super) const RATIO_DOWN: usize = 1;
    /// How hard it lifts below it.
    pub(super) const RATIO_UP: usize = 2;
    /// How fast it grabs.
    pub(super) const ATTACK: usize = 3;
    /// How fast it lets go.
    pub(super) const RELEASE: usize = 4;
    /// The band's own trim.
    pub(super) const GAIN: usize = 5;
    /// Normal, muted or soloed.
    pub(super) const STATE: usize = 6;
}

/// The first control index of `index`'s block.
pub(crate) const fn band_base(index: usize) -> usize {
    multiband_device::FIRST_BAND + index * PER_BAND
}

/// What a band's state selector offers, in its own order.
const STATE_NORMAL: usize = 0;
/// Muted.
const STATE_MUTE: usize = 1;
/// Soloed.
const STATE_SOLO: usize = 2;

/// ⛔ **Everything the tree needs one of PER CHANNEL.** A filter is state.
#[derive(Clone, Debug, Default)]
struct MultibandChannel {
    /// The three crossovers, in cascade order.
    splits: [LinkwitzRiley; CROSSOVERS],
    /// ⛔ The all-pass corrections — see the module note. In order: band 1 at
    /// the second corner, band 1 at the third, band 2 at the third.
    correctors: [LinkwitzRiley; CROSSOVERS],
}

impl MultibandChannel {
    /// Lay the corners in at a rate.
    fn prepare(&mut self, corners: [f64; CROSSOVERS], sample_rate: f64) {
        for (split, corner) in self.splits.iter_mut().zip(corners) {
            *split = LinkwitzRiley::new(corner, SECTIONS, sample_rate);
        }
        self.correctors[0] = LinkwitzRiley::new(corners[1], SECTIONS, sample_rate);
        self.correctors[1] = LinkwitzRiley::new(corners[2], SECTIONS, sample_rate);
        self.correctors[2] = LinkwitzRiley::new(corners[2], SECTIONS, sample_rate);
    }

    /// Move the corners, keeping the state.
    fn retune(&mut self, corners: [f64; CROSSOVERS], sample_rate: f64) {
        for (split, corner) in self.splits.iter_mut().zip(corners) {
            split.set_frequency(corner, sample_rate);
        }
        self.correctors[0].set_frequency(corners[1], sample_rate);
        self.correctors[1].set_frequency(corners[2], sample_rate);
        self.correctors[2].set_frequency(corners[2], sample_rate);
    }

    /// Empty every filter.
    fn reset(&mut self) {
        for split in &mut self.splits {
            split.reset();
        }
        for corrector in &mut self.correctors {
            corrector.reset();
        }
    }

    /// ⛔ **One sample into four bands that sum back to it.**
    fn split(&mut self, input: f64) -> [f64; BANDS] {
        let (low, rest) = self.splits[0].split(input);
        let (mid_low, rest) = self.splits[1].split(rest);
        let (mid_high, high) = self.splits[2].split(rest);
        // ⛔ The corrections. See the module note: without these the sum combs
        // in the crossover regions rather than being flat.
        let low = Self::all_pass(&mut self.correctors[0], low);
        let low = Self::all_pass(&mut self.correctors[1], low);
        let mid_low = Self::all_pass(&mut self.correctors[2], mid_low);

        [low, mid_low, mid_high, high]
    }

    /// ⚠ An LR crossover's two halves added back together is an all-pass at its
    /// corner — the identity the tree is corrected with.
    fn all_pass(filter: &mut LinkwitzRiley, input: f64) -> f64 {
        let (low, high) = filter.split(input);
        low + high
    }
}

/// One band's settings, read once per block.
#[derive(Clone, Copy, Debug)]
struct BandSettings {
    /// Where it starts working, in decibels.
    threshold: f64,
    /// Downward ratio.
    down: f64,
    /// Upward ratio.
    up: f64,
    /// Whether it is heard at all.
    audible: bool,
}

/// `Wavelyne Multiband` — four-band multiband dynamics.
pub(crate) struct Multiband {
    /// Its controls.
    params: Params,
    /// The tree, one per channel.
    channels: [MultibandChannel; CHANNELS],
    /// ⛔ One detector per band, **shared across the pair** — see the module
    /// note.
    followers: [Follower; BANDS],
    /// Each band's trim, smoothed.
    gains: [Smoothed; BANDS],
    /// Output trim, smoothed.
    output: Smoothed,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The deepest reduction any band last applied, for the meter.
    last_reduction_db: f64,
    /// Where the corners currently sit.
    corners: [f64; CROSSOVERS],
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Multiband {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: [MultibandChannel::default(), MultibandChannel::default()],
            followers: [Follower::new(Detection::Rms, 0.01, 0.15, 48_000.0); BANDS],
            gains: [Smoothed::glide(1.0); BANDS],
            output: Smoothed::glide(1.0),
            mix: Smoothed::glide(1.0),
            last_reduction_db: 0.0,
            corners: [120.0, 800.0, 5_000.0],
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **The three corners, in order and never crossing.** See [`MIN_SPREAD`].
    fn corners(&self) -> [f64; CROSSOVERS] {
        let first = self.params.get(multiband_device::CROSSOVER_1);
        let second = self
            .params
            .get(multiband_device::CROSSOVER_2)
            .max(first * MIN_SPREAD);
        let third = self
            .params
            .get(multiband_device::CROSSOVER_3)
            .max(second * MIN_SPREAD);
        let ceiling = self.sample_rate * 0.45;
        [first.min(ceiling), second.min(ceiling), third.min(ceiling)]
    }

    /// What every band is set to, read once per block.
    fn settings(&mut self) -> [BandSettings; BANDS] {
        // ⛔ **Solo is exclusive across the whole device**, so it has to be
        // known before any band's audibility is: a soloed band silences the
        // others, and a band cannot answer that about itself.
        let soloing = (0..BANDS)
            .any(|index| self.params.index_at(band_base(index) + band::STATE) == STATE_SOLO);

        let mut settings = [BandSettings {
            threshold: 0.0,
            down: 1.0,
            up: 1.0,
            audible: true,
        }; BANDS];
        for (index, slot) in settings.iter_mut().enumerate() {
            let base = band_base(index);
            let state = self.params.index_at(base + band::STATE);
            self.gains[index].set(level::from_db(self.params.get(base + band::GAIN)));
            *slot = BandSettings {
                threshold: self.params.get(base + band::THRESHOLD),
                down: self.params.get(base + band::RATIO_DOWN),
                up: self.params.get(base + band::RATIO_UP),
                // ⚠ Written against all three names rather than "not muted",
                // so the three states are visibly exhaustive and a fourth
                // added later cannot fall silently into the wrong one.
                audible: match state {
                    STATE_SOLO => true,
                    STATE_MUTE => false,
                    _ => !soloing && state == STATE_NORMAL,
                },
            };
            self.followers[index].set_times(
                self.params.get(base + band::ATTACK) / 1_000.0,
                self.params.get(base + band::RELEASE) / 1_000.0,
                self.sample_rate,
            );
        }
        settings
    }

    /// ⛔ **The gain one band applies at this level**, in decibels.
    ///
    /// ⚠ Downward above the threshold and upward below it, from the one
    /// detector — which is what makes the two halves consistent. A device with
    /// two detectors would compress and expand the same transient by different
    /// amounts and sound like it was fighting itself.
    fn band_gain_db(level_db: f64, settings: BandSettings) -> f64 {
        if level_db >= settings.threshold {
            gain_reduction_db(level_db, settings.threshold, settings.down, KNEE_DB)
        } else {
            // ⛔ Bounded, or the room tone gets the most gain in the mix. See
            // `UPWARD_RANGE_DB`.
            let under = (settings.threshold - level_db).min(UPWARD_RANGE_DB);
            under * (1.0 - 1.0 / settings.up.max(1.0))
        }
    }
}

impl StockDevice for Multiband {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.last_reduction_db)
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.corners = self.corners();
        for channel in &mut self.channels {
            channel.prepare(self.corners, sample_rate);
        }
        for index in 0..BANDS {
            let base = band_base(index);
            self.followers[index] = Follower::new(
                Detection::Rms,
                self.params.get(base + band::ATTACK) / 1_000.0,
                self.params.get(base + band::RELEASE) / 1_000.0,
                sample_rate,
            );
            self.gains[index].prepare(sample_rate);
        }
        self.output.prepare(sample_rate);
        self.mix.prepare(sample_rate);
        self.settle();
        self.last_reduction_db = 0.0;
    }

    fn settle(&mut self) {
        for (index, gain) in self.gains.iter_mut().enumerate() {
            gain.jump(level::from_db(
                self.params.get(band_base(index) + band::GAIN),
            ));
        }
        self.output
            .jump(level::from_db(self.params.get(multiband_device::OUTPUT)));
        self.mix
            .jump(self.params.get(multiband_device::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **Zero, and that is the LR4 path being honest.** The linear-phase
        // mode the spec asks for would report 2048; it is not built, so nothing
        // here claims it. See the module note.
        0
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
        for follower in &mut self.followers {
            follower.reset();
        }
        self.last_reduction_db = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let corners = self.corners();
        if corners != self.corners {
            self.corners = corners;
            for channel in &mut self.channels {
                channel.retune(corners, self.sample_rate);
            }
        }
        let settings = self.settings();
        self.output
            .set(level::from_db(self.params.get(multiband_device::OUTPUT)));
        self.mix.set(self.params.get(multiband_device::MIX) / 100.0);

        let mut deepest = 0.0_f64;
        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let output = self.output.advance();
            let mix = self.mix.advance();
            let mut band_gains = [1.0_f64; BANDS];
            for (slot, glide) in band_gains.iter_mut().zip(self.gains.iter_mut()) {
                *slot = glide.advance();
            }
            let bands = [
                self.channels[0].split(left[index]),
                self.channels[1].split(right[index]),
            ];
            // ⛔ **The dry path is the SUM OF THE BANDS**, not the input.
            //
            // ▶ The tree is all-pass, so blending the processed bands against
            // the raw input would comb at every crossover the moment the Mix
            // control left 100 % — the classic parallel-path bug, and here it
            // costs nothing to avoid because the phase-matched dry is already
            // in hand.
            let dry = [bands[0].iter().sum::<f64>(), bands[1].iter().sum::<f64>()];

            let mut wet = [0.0_f64; CHANNELS];
            for (which, setting) in settings.iter().enumerate() {
                // ⛔ One detector, both channels, fed by the louder — see the
                // module note.
                let loudest = bands[0][which].abs().max(bands[1][which].abs());
                let envelope = self.followers[which].process(loudest);
                let level_db = level::to_db(envelope);
                let gain_db = Self::band_gain_db(level_db, *setting);
                deepest = deepest.min(gain_db);
                if !setting.audible {
                    continue;
                }
                // ⚠ The band's own trim, gliding per sample (CRD16).
                let gain = level::from_db(gain_db) * band_gains[which];
                for channel in 0..CHANNELS {
                    wet[channel] += bands[channel][which] * gain;
                }
            }

            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]) * output;
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]) * output;
        }
        // ⚠ The deepest of the four, once per block: a meter is a display, and
        // four traces need AM-A3's panel rather than one number.
        self.last_reduction_db = deepest;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{measure_db_at, render, silence_in_silence_out, GATE_RATE};

    /// An `Wavelyne Multiband` prepared at the gate rate.
    fn multiband() -> Box<dyn StockDevice> {
        registry::build("multiband", GATE_RATE, 512).expect("strata is built")
    }

    /// ⛔ **An `Wavelyne Multiband` that is provably LINEAR**: every ratio at 1:1, so no band
    /// changes any gain and what is left is the crossover tree alone.
    ///
    /// ⚠ The flatness criterion is about the *tree*. Measuring it through a
    /// device that is also compressing would be measuring two things and
    /// blaming the wrong one.
    fn linear_multiband() -> Box<dyn StockDevice> {
        let mut device = multiband();
        for index in 0..BANDS {
            let base = band_base(index);
            device.set_param(base + band::RATIO_DOWN, 1.0);
            device.set_param(base + band::RATIO_UP, 1.0);
        }
        device
    }

    /// ⛔ **The magnitude response at one frequency, from the impulse
    /// response.**
    ///
    /// ▶ **Why not `measure_db_at`.** That correlates a finite sine against
    /// itself, and its own error is a few hundredths of a decibel — worse at
    /// low frequencies, where a 30 Hz probe fits fifteen cycles into the window.
    /// This device is held to **±0.01 dB**, which is smaller than the ruler.
    /// The impulse response is the exact answer and costs less to compute.
    fn response_db_at(device: &mut dyn StockDevice, freq_hz: f64) -> f64 {
        let length = 1 << 15;
        let mut input = vec![0.0_f64; length];
        input[0] = 1.0;
        let output = render(device, &input, 128);
        let omega = core::f64::consts::TAU * freq_hz / GATE_RATE;
        let mut real = 0.0;
        let mut imag = 0.0;
        for (n, value) in output.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = omega * n as f64;
            real += value * phase.cos();
            imag -= value * phase.sin();
        }
        20.0 * real.hypot(imag).log10()
    }

    /// The corners the probes bracket, and one either side of each.
    const CROSSOVER_PROBES: [f64; 17] = [
        30.0, 80.0, 110.0, 120.0, 130.0, 200.0, 600.0, 780.0, 800.0, 820.0, 1_500.0, 4_000.0,
        4_900.0, 5_000.0, 5_100.0, 9_000.0, 15_000.0,
    ];

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("multiband").expect("in the roster");
        assert_eq!(
            spec.params.len(),
            multiband_device::COUNT,
            "the roster and the index arithmetic disagree about how many controls Strata has"
        );
        assert_eq!(spec.params[multiband_device::CROSSOVER_1].id, "crossover_1");
        assert_eq!(spec.params[multiband_device::CROSSOVER_2].id, "crossover_2");
        assert_eq!(spec.params[multiband_device::CROSSOVER_3].id, "crossover_3");
        assert_eq!(spec.params[multiband_device::MIX].id, "mix");
        assert_eq!(spec.params[multiband_device::OUTPUT].id, "output");
        for index in 0..BANDS {
            let base = band_base(index);
            let number = index + 1;
            for (offset, leaf) in [
                (band::THRESHOLD, "threshold"),
                (band::RATIO_DOWN, "ratio_down"),
                (band::RATIO_UP, "ratio_up"),
                (band::ATTACK, "attack"),
                (band::RELEASE, "release"),
                (band::GAIN, "gain"),
                (band::STATE, "state"),
            ] {
                assert_eq!(
                    spec.params[base + offset].id,
                    format!("band{number}_{leaf}"),
                    "band {number} offset {offset}"
                );
            }
        }
    }

    #[test]
    fn unity_bands_sum_flat() {
        // ⛔⛔ **THE ACCEPTANCE CRITERION FOR THIS DEVICE**, from § 2: unity
        // bands sum to **±0.01 dB** across every crossover region.
        //
        // ▶ **And it is what the all-pass corrections are for.** Take them out
        // and the tree combs in the crossover regions — band 1 has been through
        // one crossover's phase and band 4 through three, and adding signals
        // that disagree about phase is a notch. ⚠ The probes bracket all three
        // corners deliberately: a tree that is wrong is wrong exactly there and
        // perfect everywhere else.
        for probe in CROSSOVER_PROBES {
            let mut device = linear_multiband();
            let db = response_db_at(device.as_mut(), probe);
            assert!(
                db.abs() < 0.01,
                "the tree summed to {db:.5} dB at {probe} Hz"
            );
        }
    }

    #[test]
    fn a_band_that_is_over_its_threshold_comes_down_and_the_others_do_not() {
        // ⚠ **The claim that makes it MULTIband.** A single-band compressor
        // would pull the whole signal down; this has to pull one band down and
        // leave the rest where they were.
        let mut device = multiband();
        // Band 2 spans 120 Hz to 800 Hz — 400 Hz is inside it.
        let base = band_base(1);
        device.set_param(base + band::THRESHOLD, -40.0);
        device.set_param(base + band::RATIO_DOWN, 8.0);
        let squashed = measure_db_at(device.as_mut(), 400.0, GATE_RATE);
        assert!(
            squashed < -8.0,
            "a band 20 dB over an 8:1 threshold only came down {squashed:.2} dB"
        );

        let mut untouched = multiband();
        untouched.set_param(base + band::THRESHOLD, -40.0);
        untouched.set_param(base + band::RATIO_DOWN, 8.0);
        let elsewhere = measure_db_at(untouched.as_mut(), 9_000.0, GATE_RATE);
        assert!(
            elsewhere.abs() < 0.05,
            "compressing the low mid moved 9 kHz by {elsewhere:.3} dB"
        );
    }

    #[test]
    fn upward_compression_lifts_what_is_under_the_threshold() {
        // ⚠ The half that is easy to leave unwritten, because a downward-only
        // multiband still sounds like a multiband.
        let mut device = multiband();
        let base = band_base(1);
        // ⛔ A threshold well ABOVE a −20 dBFS probe, so the band is under it.
        device.set_param(base + band::THRESHOLD, -6.0);
        device.set_param(base + band::RATIO_UP, 2.0);
        let lifted = measure_db_at(device.as_mut(), 400.0, GATE_RATE);
        assert!(
            lifted > 3.0,
            "a band under the threshold was lifted only {lifted:.2} dB"
        );
    }

    #[test]
    fn upward_compression_does_not_boost_silence_without_limit() {
        // ⛔ **The floor `UPWARD_RANGE_DB` exists for.** Without it the
        // quietest thing in a band gets the most gain in the mix, which is a
        // noise amplifier with a compressor's panel.
        let mut device = multiband();
        let base = band_base(1);
        device.set_param(base + band::THRESHOLD, 0.0);
        device.set_param(base + band::RATIO_UP, 10.0);
        let quiet = measure_db_at(device.as_mut(), 400.0, GATE_RATE);
        let ceiling = UPWARD_RANGE_DB * (1.0 - 1.0 / 10.0);
        assert!(
            quiet <= ceiling + 0.5,
            "the lift reached {quiet:.2} dB where the range caps it at {ceiling:.2}"
        );
    }

    #[test]
    fn solo_is_exclusive_and_mute_is_not() {
        // ⚠ A soloed band silences the others; a muted band silences only
        // itself. Getting these the same way round is the bug that makes a
        // solo button a mute button.
        let mut soloed = multiband();
        soloed.set_param(band_base(0) + band::STATE, 2.0);
        let inside = measure_db_at(soloed.as_mut(), 40.0, GATE_RATE);
        assert!(inside.abs() < 0.5, "the soloed band moved {inside:.2} dB");

        let mut soloed_elsewhere = multiband();
        soloed_elsewhere.set_param(band_base(0) + band::STATE, 2.0);
        let outside = measure_db_at(soloed_elsewhere.as_mut(), 9_000.0, GATE_RATE);
        assert!(outside < -40.0, "solo left 9 kHz at {outside:.2} dB");

        let mut muted = multiband();
        muted.set_param(band_base(0) + band::STATE, 1.0);
        let elsewhere = measure_db_at(muted.as_mut(), 9_000.0, GATE_RATE);
        assert!(
            elsewhere.abs() < 0.05,
            "muting the low band moved 9 kHz by {elsewhere:.3} dB"
        );
    }

    #[test]
    fn the_mix_control_does_not_comb_against_its_own_dry() {
        // ⛔ **The single most common bug in a parallel path**, and the reason
        // the dry here is the sum of the bands rather than the input: the tree
        // is all-pass, so a raw dry would comb at every crossover the moment
        // the Mix control left 100 %.
        for mix in [0.0, 25.0, 50.0, 75.0] {
            for probe in [110.0, 120.0, 130.0, 790.0, 800.0, 810.0, 5_000.0] {
                let mut device = linear_multiband();
                device.set_param(multiband_device::MIX, mix);
                let db = response_db_at(device.as_mut(), probe);
                assert!(
                    db.abs() < 0.01,
                    "at {mix} % mix, {probe} Hz read {db:.5} dB"
                );
            }
        }
    }

    #[test]
    fn crossovers_that_would_cross_are_clamped_rather_than_refused() {
        // ⚠ A producer dragging crossover 2 down past crossover 1 should feel
        // it stop, not have the device go silent or invert a band.
        let mut device = multiband();
        device.set_param(multiband_device::CROSSOVER_1, 2_000.0);
        device.set_param(multiband_device::CROSSOVER_2, 100.0);
        device.set_param(multiband_device::CROSSOVER_3, 50.0);
        let db = measure_db_at(device.as_mut(), 1_000.0, GATE_RATE);
        assert!(
            db.abs() < 0.05,
            "crossed corners cost {db:.4} dB rather than being clamped"
        );
    }

    #[test]
    fn multiband_declares_no_latency_and_answers_immediately() {
        // ⛔ **Zero declared, and the response starts on the sample it was
        // given.** ⚠ It is deliberately NOT asserted that the impulse's *peak*
        // is at zero, which is what `measure_latency` looks for: an LR tree
        // sums to an all-pass, and an all-pass spreads an impulse over several
        // samples with its largest one a little late. That is phase, not
        // latency, and delaying every other track to compensate for it would be
        // wrong — the same reason an equaliser declares zero.
        let mut device = linear_multiband();
        assert_eq!(device.latency_samples(), 0);

        let mut input = vec![0.0_f64; 512];
        input[0] = 1.0;
        let output = render(device.as_mut(), &input, 128);
        assert!(
            output[0].abs() > 1e-6,
            "the tree took {} on the sample it was handed the impulse",
            output[0]
        );
    }

    #[test]
    fn multiband_makes_no_sound_out_of_silence() {
        assert!(silence_in_silence_out("multiband"));
    }
}
