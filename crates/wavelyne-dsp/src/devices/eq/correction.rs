//! ⛔⛔ **A LISTENING CORRECTION, AS `Wavelyne EQ` PLAYS IT** — TASK-868 (the owner, 2026-11-14:
//! *"on master - headphones toggle for picking your headphones that you own and it tuning the
//! master to your headphones type so mixes sound good everywhere"*).
//!
//! ▶ A headphone's correction curve is published as a preamp and a handful of second-order
//! sections: a low shelf, bells and a high shelf, each a frequency, a gain and a Q, the RBJ
//! cookbook's. At 12 dB/oct every band of `Wavelyne EQ` is that cookbook's section, so the curve
//! is this device's own controls and nothing else — one equaliser, never a second
//! (`never_two_of_the_same`). Its phase is the device's own choice too: zero latency (the
//! sections themselves, minimum phase) or linear phase.
//!
//! ⚠ This file says only which controls a curve is. Where it runs — on what the producer hears
//! and never in a render — is `wavelyne_audio::correction`.

use super::eq_bands::BANDS;
use super::eq_layout::{band_index, Field, G_PHASE_MODE, W_OUTPUT};

/// The device's shape list holds these three at these places (`registry.rs`'s `EQ_SHAPES`).
const SHAPE_LOW_SHELF: f64 = 1.0;
const SHAPE_BELL: f64 = 2.0;
const SHAPE_HIGH_SHELF: f64 = 3.0;
/// `Linear phase`, in the device's phase modes; zero is `Zero latency`.
const PHASE_LINEAR: f64 = 2.0;

/// ⛔ **How many sections a correction may have**: the device's bands, all of them.
pub const CORRECTION_BANDS: usize = BANDS;

/// What a section of a correction curve is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrectionShape {
    /// A shelf under its frequency.
    LowShelf,
    /// A bell at its frequency.
    Bell,
    /// A shelf over its frequency.
    HighShelf,
}

/// ⛔ **One section of a correction curve**, in the units it is published in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CorrectionBand {
    /// Its shape.
    pub shape: CorrectionShape,
    /// Its frequency, Hz: a bell's centre, a shelf's midpoint.
    pub hz: f64,
    /// Its gain, dB.
    pub gain_db: f64,
    /// Its Q.
    pub q: f64,
}

/// ⛔⛔ **THE CONTROLS OF AN `Wavelyne EQ` THAT PLAYS THIS CURVE** — the device's whole list, in
/// its own order: every control at its default, every band off but the curve's, the preamp on the
/// Output Trim, and the phase as asked.
///
/// ⚠ Each value is held to its control's range, as the device holds it at its door, so what this
/// answers is what will be played. ⚠ A curve with more sections than the device has bands keeps
/// its first [`CORRECTION_BANDS`]: the caller refuses a longer one before it gets here
/// (`wavelyne_app::headphones`).
#[must_use]
pub fn correction_controls(
    bands: &[CorrectionBand],
    preamp_db: f64,
    linear_phase: bool,
) -> Vec<f64> {
    let Some(spec) = crate::registry::find("eq") else {
        return Vec::new();
    };
    let mut controls: Vec<f64> = spec.params.iter().map(|param| param.default).collect();
    let mut set = |index: usize, value: f64| {
        if let (Some(slot), Some(param)) = (controls.get_mut(index), spec.params.get(index)) {
            *slot = param.clamp(value);
        }
    };
    for band in 0..BANDS {
        set(band_index(band, Field::On), 0.0);
    }
    for (at, band) in bands.iter().take(BANDS).enumerate() {
        let shape = match band.shape {
            CorrectionShape::LowShelf => SHAPE_LOW_SHELF,
            CorrectionShape::Bell => SHAPE_BELL,
            CorrectionShape::HighShelf => SHAPE_HIGH_SHELF,
        };
        set(band_index(at, Field::Shape), shape);
        set(band_index(at, Field::Frequency), band.hz);
        set(band_index(at, Field::Gain), band.gain_db);
        set(band_index(at, Field::Q), band.q);
        set(band_index(at, Field::On), 1.0);
    }
    set(W_OUTPUT, preamp_db);
    set(G_PHASE_MODE, if linear_phase { PHASE_LINEAR } else { 0.0 });
    controls
}

/// ⛔⛔ **THE EQUALISER THAT PLAYS A CURVE, BUILT — AND HOW LATE IT IS, IN THE SAME BREATH.**
/// Off the audio thread, always: it allocates. `controls` is the device's whole list
/// ([`correction_controls`]); the device comes back settled there, with its latency in frames
/// (nothing in zero-latency mode, the linear-phase frame otherwise).
///
/// ⚠ **The two together, never the device alone** — the rule the render graph's one door keeps
/// for every device it builds (`wavelyne_audio`'s `one_door_to_a_stock_device`): a caller
/// cannot take a device without being handed the number. ⚠ This one is NOT a device of the
/// plan: it runs on what is heard, after the plan, so its latency is never part of the plan's
/// compensation — it is how much later the monitoring is, and the caller is told so here.
#[must_use]
pub fn correction_device(
    controls: &[f64],
    sample_rate: f64,
    max_block: usize,
) -> Option<(Box<dyn crate::device::StockDevice>, u32)> {
    let listed: Vec<(usize, f64)> = controls.iter().copied().enumerate().collect();
    let device = crate::registry::build_with("eq", &listed, sample_rate, max_block)?;
    let latency = device.latency_samples();
    Some((device, latency))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Block, Context, StockDevice};

    const RATE: f64 = 48_000.0;

    /// ⚠ A made-up curve of the published kind — a shelf at each end and bells between, boosts
    /// and cuts, wide and narrow. Never a real model's numbers: nothing measured is in this
    /// repository.
    fn curve() -> (Vec<CorrectionBand>, f64) {
        let band = |shape, hz, gain_db, q| CorrectionBand {
            shape,
            hz,
            gain_db,
            q,
        };
        (
            vec![
                band(CorrectionShape::LowShelf, 110.0, 7.5, 0.7),
                band(CorrectionShape::Bell, 52.0, -6.0, 0.6),
                band(CorrectionShape::Bell, 240.0, 3.2, 2.0),
                band(CorrectionShape::Bell, 900.0, 1.6, 0.8),
                band(CorrectionShape::Bell, 2_800.0, -2.4, 5.0),
                band(CorrectionShape::Bell, 3_900.0, 2.1, 5.5),
                band(CorrectionShape::Bell, 5_600.0, -4.0, 1.1),
                band(CorrectionShape::Bell, 7_400.0, -1.2, 3.0),
                band(CorrectionShape::HighShelf, 10_000.0, 3.5, 0.7),
            ],
            -6.5,
        )
    }

    /// ⛔ **The RBJ cookbook, written out**: one section's gain at `hz`, dB. ⚠ The shelves take
    /// their Q the way the published curves mean it (`alpha = sin(w0) / 2Q`).
    fn cookbook_db(band: &CorrectionBand, hz: f64) -> f64 {
        let a = 10f64.powf(band.gain_db / 40.0);
        let w0 = core::f64::consts::TAU * band.hz / RATE;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * band.q);
        let root = 2.0 * a.sqrt() * alpha;
        let (b, den) = match band.shape {
            CorrectionShape::Bell => (
                [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
                [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
            ),
            CorrectionShape::LowShelf => (
                [
                    a * ((a + 1.0) - (a - 1.0) * cos + root),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                    a * ((a + 1.0) - (a - 1.0) * cos - root),
                ],
                [
                    (a + 1.0) + (a - 1.0) * cos + root,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                    (a + 1.0) + (a - 1.0) * cos - root,
                ],
            ),
            CorrectionShape::HighShelf => (
                [
                    a * ((a + 1.0) + (a - 1.0) * cos + root),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                    a * ((a + 1.0) + (a - 1.0) * cos - root),
                ],
                [
                    (a + 1.0) - (a - 1.0) * cos + root,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos),
                    (a + 1.0) - (a - 1.0) * cos - root,
                ],
            ),
        };
        let w = core::f64::consts::TAU * hz / RATE;
        let power = |c: [f64; 3]| {
            let re = c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos();
            let im = -c[1] * w.sin() - c[2] * (2.0 * w).sin();
            re * re + im * im
        };
        10.0 * (power(b) / power(den)).log10()
    }

    /// The whole published curve at `hz`, dB: every section and the preamp.
    fn published_db(bands: &[CorrectionBand], preamp_db: f64, hz: f64) -> f64 {
        preamp_db + bands.iter().map(|band| cookbook_db(band, hz)).sum::<f64>()
    }

    /// A third of an octave apart, 20 Hz to 20 kHz.
    fn frequencies() -> Vec<f64> {
        (0..=30)
            .map(|n| 20.0 * 2f64.powf(f64::from(n) / 3.0))
            .collect()
    }

    /// ⛔⛔ **THE APPLIED CURVE IS THE PUBLISHED ONE** — the roadmap's *the applied curve matches
    /// the model's data within 0.5 dB*: `Wavelyne EQ`'s own curve, from the controls this file
    /// answers, against the cookbook written out, at every third of an octave.
    #[test]
    fn the_eq_set_this_way_draws_the_published_curve() {
        let (bands, preamp_db) = curve();
        let controls = correction_controls(&bands, preamp_db, false);
        let freqs = frequencies();
        let drawn = super::super::curve_from_params(&controls, &freqs, RATE).expect("an EQ");
        let mut worst = 0.0_f64;
        for (hz, got) in freqs.iter().zip(&drawn) {
            let want = published_db(&bands, preamp_db, *hz);
            worst = worst.max((got - want).abs());
            assert!(
                (got - want).abs() < 0.5,
                "⛔ at {hz:.0} Hz the EQ draws {got:.2} dB and the curve is {want:.2} dB"
            );
        }
        // ⚠ And it is a curve: this is not flat against flat.
        let span = drawn.iter().fold(0.0_f64, |most, db| most.max(db.abs()));
        assert!(span > 5.0, "the curve is all but flat: {span:.2} dB");
        println!("worst departure from the published curve: {worst:.4} dB");
    }

    /// The gain a running device gives a steady tone at `hz`, dB.
    fn heard_db(device: &mut dyn StockDevice, hz: f64) -> f64 {
        let frames = 24_000;
        let late = device.latency_samples() as usize;
        let tone: Vec<f64> = (0..frames + late)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / RATE;
                0.25 * (core::f64::consts::TAU * hz * t).sin()
            })
            .collect();
        let mut out = Vec::with_capacity(tone.len());
        for chunk in tone.chunks(256) {
            let mut samples: Vec<f64> = chunk.iter().chain(chunk.iter()).copied().collect();
            let mut block = Block::split(&mut samples, Context::default());
            device.process(&mut block);
            out.extend_from_slice(&samples[..chunk.len()]);
        }
        let rms = |signal: &[f64]| {
            #[allow(clippy::cast_precision_loss)]
            let count = signal.len() as f64;
            (signal.iter().map(|x| x * x).sum::<f64>() / count).sqrt()
        };
        // ⚠ The second half, once the sections have settled.
        let from = late + frames / 2;
        20.0 * (rms(&out[from..]) / rms(&tone[frames / 2..frames])).log10()
    }

    /// ⛔ **And it is what the running engine plays**, in both phases: a tone through the device
    /// built with these controls comes out at the published gain, within the same half decibel.
    #[test]
    fn the_running_eq_plays_the_published_curve_in_both_phases() {
        let (bands, preamp_db) = curve();
        for linear_phase in [false, true] {
            let controls = correction_controls(&bands, preamp_db, linear_phase);
            let listed: Vec<(usize, f64)> = controls.iter().copied().enumerate().collect();
            for hz in [60.0, 240.0, 1_000.0, 2_800.0, 5_600.0, 12_000.0] {
                let mut device =
                    crate::registry::build_with("eq", &listed, RATE, 256).expect("built");
                let got = heard_db(device.as_mut(), hz);
                let want = published_db(&bands, preamp_db, hz);
                assert!(
                    (got - want).abs() < 0.5,
                    "⛔ linear phase {linear_phase}: at {hz:.0} Hz it plays {got:.2} dB and the curve is {want:.2} dB"
                );
            }
            // ⚠ Zero latency answers in the same sample; linear phase says how late it is —
            // and the builder hands that number over with the device.
            let (device, latency) = correction_device(&controls, RATE, 256).expect("built");
            assert_eq!(latency, device.latency_samples());
            assert_eq!(latency > 0, linear_phase);
        }
    }

    /// ⛔ **Only the curve's bands play**: the device's own four starting bands are off, a
    /// control is held to its range, and no curve at all is the device flat at the preamp.
    #[test]
    fn only_the_curves_bands_play_and_every_value_is_held_to_its_range() {
        let spec = crate::registry::find("eq").expect("the EQ is on the roster");
        let (bands, preamp_db) = curve();
        let controls = correction_controls(&bands, preamp_db, true);
        assert_eq!(controls.len(), spec.params.len());
        for band in 0..CORRECTION_BANDS {
            let on = controls[band_index(band, Field::On)];
            assert!(
                on == if band < bands.len() { 1.0 } else { 0.0 },
                "band {band}"
            );
        }
        assert!(controls[G_PHASE_MODE] == PHASE_LINEAR);
        assert!((controls[W_OUTPUT] - preamp_db).abs() < 1e-12);
        // No curve: flat at the preamp, whatever the frequency.
        let flat = correction_controls(&[], -3.0, false);
        let drawn = super::super::curve_from_params(&flat, &frequencies(), RATE).expect("an EQ");
        assert!(drawn.iter().all(|db| (db + 3.0).abs() < 1e-6), "{drawn:?}");
        // Out of range: held at the door, as the device holds it.
        let wild = correction_controls(
            &[CorrectionBand {
                shape: CorrectionShape::Bell,
                hz: 1.0e9,
                gain_db: 99.0,
                q: 0.0,
            }],
            -99.0,
            false,
        );
        assert!(wild[band_index(0, Field::Frequency)] == 20_000.0);
        assert!(wild[band_index(0, Field::Gain)] == 24.0);
        assert!(wild[band_index(0, Field::Q)] == 0.1);
        assert!(wild[W_OUTPUT] == -24.0);
        // More sections than bands: the first of them, and no index past the list.
        let many = vec![curve().0[2]; CORRECTION_BANDS + 5];
        assert_eq!(
            correction_controls(&many, 0.0, false).len(),
            spec.params.len()
        );
    }
}
