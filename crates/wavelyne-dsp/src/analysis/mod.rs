//! ⛔ **Analysis that watches the mix rather than changing it.**
//!
//! ▶ Everything here reads audio and produces a number for a producer to look
//! at. Nothing in this module is in the signal path, and nothing in it runs on
//! the audio thread — the audio thread's only job is to drop a block into a
//! [`crate::ring::SampleRing`] and carry on.
//!
//! ⛔ **Arithmetic, never a model.** § F-16 says it in the spec and it is
//! repeated here because it is the rule that decides what may be added: a
//! masking figure is an overlap calculation over band energies. It is not
//! intelligent, it is not smart, and the copy that describes it says so.

/// ⛔ A producer's own impulse response read into `Wavelyne Reverb`'s
/// settings — TASK-643. Analysis only: nothing of the file is played.
pub mod impulse;
/// ⛔ A dynamics device's level curve, measured by running it — TASK-414.
pub mod level;
pub mod masking;
pub mod transfer;

/// ⛔ **The ISO third-octave band centres, 20 Hz to 20 kHz.**
///
/// ▶ **Written here because the tree had none.** Nothing in `fft.rs`,
/// `level.rs`, `registry.rs` or the devices carried a band table, so this is the
/// first one — and it is deliberately a plain table rather than a computed
/// series, because the published centres are rounded preferred numbers and a
/// generated series drifts from them at the ends.
///
/// ⚠ **Thirty-one bands.** That is the audible span at third-octave resolution,
/// which is the resolution masking is audible at: narrower bands make the matrix
/// twitch on a bass note, wider ones stop distinguishing a kick from a bass.
pub const BAND_CENTRES_HZ: [f64; 31] = [
    20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0,
    500.0, 630.0, 800.0, 1_000.0, 1_250.0, 1_600.0, 2_000.0, 2_500.0, 3_150.0, 4_000.0, 5_000.0,
    6_300.0, 8_000.0, 10_000.0, 12_500.0, 16_000.0, 20_000.0,
];

/// How many bands a spectrum is reduced to.
pub const BANDS: usize = BAND_CENTRES_HZ.len();

/// ⚠ The third-octave ratio, `2^(1/6)`, which is the half-width either side of a
/// centre. A third-octave band spans `centre / 2^(1/6)` to `centre * 2^(1/6)`.
const HALF_WIDTH: f64 = 1.122_462_048_309_373;

/// ⛔ **The low edge of a band, in hertz.**
#[must_use]
pub fn band_low_hz(band: usize) -> f64 {
    BAND_CENTRES_HZ.get(band).copied().unwrap_or(0.0) / HALF_WIDTH
}

/// ⛔ **The high edge of a band, in hertz.**
#[must_use]
pub fn band_high_hz(band: usize) -> f64 {
    BAND_CENTRES_HZ.get(band).copied().unwrap_or(0.0) * HALF_WIDTH
}

/// ⛔ **Which band a frequency falls in, or `None` above or below the table.**
///
/// ⚠ **Edges resolve down, and that is a decision rather than an accident.** The
/// bands touch: one band's high edge is the next one's low edge to within
/// floating point, and a frequency landing exactly there must go to exactly one
/// of them or its energy is counted twice.
#[must_use]
pub fn band_of(hz: f64) -> Option<usize> {
    if !hz.is_finite() || hz < band_low_hz(0) || hz >= band_high_hz(BANDS - 1) {
        return None;
    }
    (0..BANDS).find(|&band| hz < band_high_hz(band))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bands_ascend_and_touch() {
        for band in 1..BANDS {
            assert!(
                BAND_CENTRES_HZ[band] > BAND_CENTRES_HZ[band - 1],
                "band {band} is not above the one below it"
            );
            // ⚠ Touching within 2 %: the published centres are rounded preferred
            // numbers, so consecutive edges do not meet exactly and a tighter
            // bound would be asserting the rounding rather than the coverage.
            let gap = (band_low_hz(band) - band_high_hz(band - 1)).abs();
            assert!(
                gap / BAND_CENTRES_HZ[band] < 0.02,
                "bands {} and {band} leave a hole of {gap} Hz",
                band - 1
            );
        }
    }

    #[test]
    fn a_frequency_lands_in_exactly_one_band() {
        // ⛔ The double-counting guard: every probe must be claimed once, never
        // twice and never not at all.
        for hz in [30.0, 100.0, 440.0, 1_000.0, 3_150.0, 9_000.0, 18_000.0] {
            let claimed: Vec<usize> = (0..BANDS)
                .filter(|&band| hz >= band_low_hz(band) && hz < band_high_hz(band))
                .collect();
            assert_eq!(claimed.len(), 1, "{hz} Hz was claimed by {claimed:?}");
            assert_eq!(
                band_of(hz),
                Some(claimed[0]),
                "band_of disagreed at {hz} Hz"
            );
        }
    }

    #[test]
    fn nothing_outside_the_audible_span_is_claimed() {
        assert_eq!(band_of(1.0), None);
        assert_eq!(band_of(30_000.0), None);
        assert_eq!(band_of(f64::NAN), None);
        assert_eq!(band_of(f64::INFINITY), None);
    }

    #[test]
    fn a_centre_falls_in_its_own_band() {
        for (band, &centre) in BAND_CENTRES_HZ.iter().enumerate() {
            assert_eq!(
                band_of(centre),
                Some(band),
                "{centre} Hz is not in band {band}"
            );
        }
    }
}
