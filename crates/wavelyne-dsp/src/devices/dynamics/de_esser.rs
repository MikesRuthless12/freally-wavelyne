use super::de_esser;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::Params;
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, OnePole, Svf};
use crate::level;

/// ⛔ **How long `Wavelyne De-Esser` averages each band's power over**, in seconds.
///
/// ⚠ Five milliseconds: longer than a cycle of anything in the reference band
/// down to 200 Hz, so a zero crossing is averaged away, and short against an
/// /s/, which lasts a hundred.
const DE_ESSER_POWER_S: f64 = 0.005;

/// Below this total band power — −140 dB — there is nothing to de-ess.
const DE_ESSER_SILENT_POWER: f64 = 1e-14;

/// `Wavelyne De-Esser` — the de-esser.
///
/// ⛔⛔ **ITS SPLIT BAND IS THE STUDIO'S — TASK-411.** ▶ *"The name stays, the
/// better DSP goes inside"* (the owner, 2026-11-04). Freally Handscore's
/// de-esser (the merge's `wavelyne_studio::deesser`) was measured against this
/// one (`tests/never_two_of_the_same.rs`): set to take the same 6 dB from a
/// voice's "s", the two touched the voice alike (−0.05 and −0.08 dB under it),
/// neither caught an "s" out of phase, the studio's took 0.6 dB less from a
/// cymbal, and it cost a quarter as much a block — most of this one's went on
/// redesigning a bell filter EVERY SAMPLE as the reduction moved. Its detector
/// could not come in: it measures an absolute band level where this one's
/// Threshold measures the band's share of the sound (with Shape Sense's
/// crossing density), so every preset's Threshold would have meant something
/// else and Shape Sense nothing. **Its split did**: `x + (g − 1)·band(x)`, the
/// band a band-pass per channel, its frequency designed once a block. ⚠ With
/// the studio's fixed band the cut came out narrower than the bell's (a
/// broadband "s" lost 4.8 dB where it had lost 6.0, and this device's own
/// sibilance-against-broadband test failed), so the band's Q follows the cut
/// — `q·√g`, one division a sample — which makes the split exactly the bell
/// it replaced: every preset cuts the same shape, and the `tan` and `powf` a
/// sample are gone. The studio's de-esser is gone.
pub(crate) struct DeEsser {
    /// Its controls.
    params: Params,
    /// The sibilant band's energy.
    sibilant: Svf,
    /// The reference band's energy.
    reference: Svf,
    /// ⛔ **The sibilant band's POWER, smoothed** — see `DeEsser::process`
    /// (CRD5).
    sibilant_power: OnePole,
    /// ⛔ **And the reference band's.**
    reference_power: OnePole,
    /// The follower over the sibilance measure.
    follower: Follower,
    /// The band being reduced, for split mode — a band-pass, 0 dB at its
    /// centre, **per channel**, because it is in the audio path rather than in
    /// the detector. See the type's note (TASK-411).
    band: [Svf; CHANNELS],
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The last zero crossing's sign, for the density measure.
    last_sign: f64,
    /// Running zero-crossing density.
    density: f64,
}

// `Wavelyne De-Esser`'s control indices, in panel order.
/// Threshold.
pub(super) const THRESHOLD: usize = 0;
/// The most it will reduce.
pub(super) const RANGE: usize = 1;
/// Where the sibilance is.
pub(super) const FREQUENCY: usize = 2;
/// How wide.
pub(super) const WIDTH: usize = 3;
/// Split the band out, or duck the whole signal.
pub(super) const MODE: usize = 4;
/// How much the spectral-shape measure counts.
pub(super) const SHAPE_SENSE: usize = 5;
/// Attack.
pub(super) const ATTACK: usize = 6;
/// Release.
pub(super) const RELEASE: usize = 7;
/// Listen to the detector or to what was removed.
pub(super) const LISTEN: usize = 8;
/// Dry/wet.
pub(super) const MIX: usize = 9;

impl DeEsser {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            sibilant: Svf::default(),
            reference: Svf::default(),
            sibilant_power: OnePole::from_time(DE_ESSER_POWER_S, 48_000.0),
            reference_power: OnePole::from_time(DE_ESSER_POWER_S, 48_000.0),
            follower: Follower::new(Detection::Rms, 0.001, 0.06, 48_000.0),
            band: [Svf::default(); CHANNELS],
            sample_rate: 48_000.0,
            last_sign: 0.0,
            density: 0.0,
        }
    }
}

impl StockDevice for DeEsser {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.follower = Follower::new(Detection::Rms, 0.001, 0.06, sample_rate);
        self.sibilant_power = OnePole::from_time(DE_ESSER_POWER_S, sample_rate);
        self.reference_power = OnePole::from_time(DE_ESSER_POWER_S, sample_rate);
        self.sibilant = Svf::new(Band::high_pass(5_000.0, 0.707), sample_rate);
        self.reference = Svf::new(Band::low_pass(5_000.0, 0.707), sample_rate);
        self.band = [Svf::new(Band::band_pass(7_000.0, 2.0), sample_rate); CHANNELS];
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
        self.sibilant.reset();
        self.reference.reset();
        self.sibilant_power.reset();
        self.reference_power.reset();
        for band in &mut self.band {
            band.reset();
        }
        self.follower.reset();
        self.last_sign = 0.0;
        self.density = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let threshold = self.params.get(de_esser::THRESHOLD);
        let range = self.params.get(de_esser::RANGE);
        let frequency = self.params.get(de_esser::FREQUENCY);
        let width = self.params.get(de_esser::WIDTH);
        let split = self.params.index_at(de_esser::MODE) == 0;
        let shape_sense = self.params.get(de_esser::SHAPE_SENSE) / 100.0;
        let listen = self.params.index_at(de_esser::LISTEN);
        let mix = self.params.get(de_esser::MIX) / 100.0;

        self.follower.set_times(
            self.params.get(de_esser::ATTACK) / 1_000.0,
            self.params.get(de_esser::RELEASE) / 1_000.0,
            self.sample_rate,
        );
        self.sibilant
            .set(Band::high_pass(frequency * 0.7, 0.707), self.sample_rate);
        self.reference
            .set(Band::low_pass(frequency * 0.7, 0.707), self.sample_rate);
        // ⚠ Q from octaves: the standard conversion, so "1.5 oct" means the
        // same here as it does on every other panel in the product.
        let q = (2.0_f64.powf(width * 0.5)) / (2.0_f64.powf(width) - 1.0);
        // ⛔ TASK-411: the split band's frequency, designed once a block; its
        // width follows the reduction a sample at a time (see the type).
        let design = Band::band_pass(frequency, q).coefficients(self.sample_rate);

        // Zero-crossing density's smoothing, per sample.
        let density_pole = (-1.0 / (0.005 * self.sample_rate)).exp();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let inputs = [left[index], right[index]];
            // ⛔ Linked: sibilance is a property of the voice, not of a side.
            let summed = (inputs[0] + inputs[1]) * 0.5;
            let high = self.sibilant.process(summed);
            let low = self.reference.process(summed);

            // ⛔ **Spectral shape, not raw high-frequency level.** A cymbal
            // tail is loud up there and is not sibilance; the ratio of band
            // energies plus the zero-crossing density is what tells them apart,
            // and it is the row's whole claim.
            let sign = if summed >= 0.0 { 1.0 } else { -1.0 };
            let crossed = if (sign - self.last_sign).abs() > 1.0 {
                1.0
            } else {
                0.0
            };
            self.last_sign = sign;
            self.density = density_pole.mul_add(self.density - crossed, crossed);

            // ⛔⛔ **CRD5 — A RATIO OF SMOOTHED ENERGIES, NOT OF TWO SAMPLES.**
            //
            // ▶ It was `|high| / |low|` sample by sample, and a band crosses
            // zero twice a cycle: at every crossing of the low band the ratio
            // shot to +180 dB, the RMS follower caught the spike, and a vowel
            // with nothing above 2 kHz was ducked by the full Range. Each
            // band's power is averaged first, over a few milliseconds, and the
            // measure is their quotient — which is what "the ratio of band
            // energies" in the note below always meant.
            let high_power = self.sibilant_power.process(high * high);
            let low_power = self.reference_power.process(low * low);
            let ratio_db = if high_power + low_power < DE_ESSER_SILENT_POWER {
                // ⚠ Nothing in either band is nothing to de-ess, not a ratio
                // of two zeros.
                level::SILENCE_DB
            } else {
                level::power_to_db(high_power / low_power.max(DE_ESSER_SILENT_POWER))
            };
            // The density term lifts the measure when the waveform is crossing
            // often, which is what /s/ does and what a tonal cymbal does not.
            let weighted = shape_sense.mul_add(self.density * 20.0, ratio_db);
            let envelope = self.follower.process(level::from_db(weighted));
            let measured_db = level::to_db(envelope);

            let over = (measured_db - threshold).max(0.0);
            let reduction = -(over.min(range));
            let gain = level::from_db(reduction);
            // ⚠ `q·√g`: at no reduction the band is the panel's; as the cut
            // deepens it widens, exactly as the bell's did.
            let shaped = design.normalised_band_pass(q * gain.sqrt());
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let input = inputs[channel];
                // ⛔ TASK-411: the studio's split — the band taken down by the
                // reduction and the rest untouched. ⚠ The band runs every sample,
                // reducing or not, so it is warm the moment an "s" arrives.
                self.band[channel].set_coefficients(shaped);
                let banded = self.band[channel].process(input);
                let wet = if split {
                    (gain - 1.0).mul_add(banded, input)
                } else {
                    input * gain
                };
                lane[index] = match listen {
                    1 => high,
                    2 => input - wet,
                    _ => mix.mul_add(wet - input, input),
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{render, GATE_RATE};

    #[test]
    fn the_de_esser_fires_on_sibilance_and_not_on_a_broadband_source() {
        // ⛔ `Wavelyne De-Esser`'s realism gate, as the property rather than the number.
        //
        // ⚠ **The first version of this test had the two signals the wrong way
        // round**, and the device was right. Sibilance is noise CONCENTRATED in
        // 5–12 kHz; a cymbal tail is broadband, with energy in the reference
        // band too. So the detector's ratio is high for the first and low for
        // the second — which is what the row's mechanism says and what the
        // measurement showed. A test that asserted the opposite would have had
        // a working device changed to satisfy it.
        let spec = registry::find("de_esser").expect("in the roster");
        let reduction_on = |broadband: bool| {
            let mut device = DeEsser::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(de_esser::THRESHOLD, -30.0);
            device.set_param(de_esser::RANGE, 18.0);
            device.set_param(de_esser::FREQUENCY, 8_000.0);
            let mut rng = crate::rng::stream(2, "test/quench");
            // Band-limited noise at 5–12 kHz is what /s/ is; flat noise across
            // the whole band is what a cymbal is.
            let mut band = crate::filter::Svf::new(
                crate::filter::Band {
                    shape: crate::filter::Shape::BandPass,
                    freq_hz: 8_000.0,
                    q: 0.8,
                    gain_db: 0.0,
                },
                GATE_RATE,
            );
            let raw: Vec<f64> = (0..24_000).map(|_| rng.bipolar()).collect();
            let shaped: Vec<f64> = if broadband {
                raw
            } else {
                raw.iter()
                    .map(|sample| band.process(*sample) * 3.0)
                    .collect()
            };
            // Level-matched, so the comparison is about shape and not level.
            let rms = (shaped.iter().map(|s| s * s).sum::<f64>() / shaped.len() as f64).sqrt();
            let input: Vec<f64> = shaped.iter().map(|s| s * 0.3 / rms.max(1e-9)).collect();
            let output = render(&mut device, &input, 128);
            let energy =
                |signal: &[f64]| signal.iter().map(|s| s * s).sum::<f64>() / signal.len() as f64;
            level::power_to_db(energy(&output[12_000..]) / energy(&input[12_000..]))
        };
        let broadband = reduction_on(true);
        let sibilant = reduction_on(false);
        assert!(
            sibilant < broadband - 3.0,
            "the detector did not tell shape from level              (sibilant {sibilant:.2} dB, broadband {broadband:.2} dB)"
        );
    }

    #[test]
    fn a_de_esser_leaves_a_tone_with_no_top_end_alone() {
        // ⛔⛔ **CRD5 — THE DETECTOR DIVIDED TWO INSTANTANEOUS SAMPLES.**
        //
        // ▶ `|high| / |low|`, per sample: every time the low band crossed zero
        // — twice a cycle of anything — the ratio went to infinity, the
        // follower caught the spike, and the de-esser ducked a bass note. The
        // ratio is of the two bands' ENERGIES, each smoothed first.
        let spec = registry::find("de_esser").expect("in the roster");
        let reduction = |input: &[f64]| -> f64 {
            let mut device = DeEsser::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(de_esser::MODE, 1.0); // Wide: the whole signal ducks.
            let output = render(&mut device, input, 480);
            let energy =
                |signal: &[f64]| signal.iter().map(|s| s * s).sum::<f64>() / signal.len() as f64;
            level::power_to_db(energy(&output[12_000..]) / energy(&input[12_000..]))
        };
        // A 220 Hz tone with its first eight harmonics — a voice's vowel,
        // nothing above 2 kHz.
        let vowel: Vec<f64> = (0..48_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / GATE_RATE;
                (1..=8)
                    .map(|k| {
                        let k = f64::from(k);
                        0.3 / k * (core::f64::consts::TAU * 220.0 * k * at).sin()
                    })
                    .sum()
            })
            .collect();
        let on_vowel = reduction(&vowel);
        assert!(
            on_vowel > -0.5,
            "a vowel with nothing above 2 kHz was de-essed by {on_vowel:.2} dB"
        );
        // ⚠ The presence half: /s/ still comes down.
        let mut rng = crate::rng::stream(3, "test/quench/s");
        let mut band =
            crate::filter::Svf::new(crate::filter::Band::band_pass(8_000.0, 1.5), GATE_RATE);
        let sibilance: Vec<f64> = (0..48_000).map(|_| band.process(rng.bipolar())).collect();
        let on_sibilance = reduction(&sibilance);
        assert!(
            on_sibilance < -3.0,
            "sibilance came down by only {on_sibilance:.2} dB"
        );
    }
}
