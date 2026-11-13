//! ⛔⛔ **A producer's own impulse response, read into `Wavelyne Reverb`'s
//! settings** — TASK-643 (the register's "settings matched from the user's own
//! impulse-response file").
//!
//! ▶ **Analysis, never convolution.** The file is measured — when it starts,
//! how long it rings overall and in each octave, how loud each octave starts —
//! and the answer is a list of the reverb's own controls set to match: its
//! natural mode, the decay, the size that decay calls its own, the pre-delay,
//! the decay-rate EQ's bands and the post EQ's. Nothing of the file is kept or
//! played; the reverb that sounds is the algorithm.
//!
//! ⚠ **A sweep is refused.** A recorded sine sweep (or a file whose loudest
//! moment is late, or that never decays) is not an impulse response, and
//! reading one as one would set the decay to the sweep's length. ⛔ No impulse
//! response ships with Wavelyne (§ F-43): this only ever reads the user's.
//! Off the audio thread; allocates.

use crate::filter::{Band, Svf};

/// ⛔ **Why a file was refused.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Under a twentieth of a second.
    TooShort,
    /// A sample that is not a number.
    NotFinite,
    /// Nothing in it.
    Silent,
    /// Its loudest moment is late, or it does not decay: a sweep, a reversed
    /// file, or a recording rather than a response.
    NotAnImpulse,
}

/// The octaves the decay and the level are read in, in hertz.
const OCTAVES: [f64; 7] = [125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0];

/// ⛔ **RT60 by Schroeder's backward integration**, T30 extrapolated — the
/// way a room's decay is measured (see `crate::fdn`'s tests). `None` when the
/// curve never spans −5 to −35 dB.
fn rt60(energy: &[f64], sample_rate: f64) -> Option<f64> {
    let total: f64 = energy.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let mut running = total;
    let mut from = None;
    let mut to = None;
    for (index, value) in energy.iter().enumerate() {
        let db = 10.0 * (running / total).max(1e-300).log10();
        if from.is_none() && db <= -5.0 {
            from = Some(index);
        }
        if db <= -35.0 {
            to = Some(index);
            break;
        }
        running -= value;
    }
    let (from, to) = (from?, to?);
    #[allow(clippy::cast_precision_loss)]
    let seconds = (to - from) as f64 / sample_rate;
    Some(seconds * 2.0)
}

/// The energy of `signal` through a band-pass at `hz`.
fn band_energy(signal: &[f64], hz: f64, sample_rate: f64) -> Vec<f64> {
    let mut band = Svf::new(Band::band_pass(hz, 1.4), sample_rate);
    signal
        .iter()
        .map(|sample| {
            let filtered = band.process(*sample);
            filtered * filtered
        })
        .collect()
}

/// ⛔⛔ **The reverb's controls, set to match `response`** — by control id, so
/// a caller applies each with `DeviceSpec::index_of`. Mono: a stereo file is
/// summed first.
///
/// # Errors
///
/// [`Refused`] when the file is not an impulse response this can read.
pub fn match_reverb(
    response: &[f64],
    sample_rate: f64,
) -> Result<Vec<(&'static str, f64)>, Refused> {
    #[allow(clippy::cast_precision_loss)]
    if (response.len() as f64) < sample_rate * 0.05 {
        return Err(Refused::TooShort);
    }
    if response.iter().any(|sample| !sample.is_finite()) {
        return Err(Refused::NotFinite);
    }
    let (peak_at, peak) =
        response
            .iter()
            .enumerate()
            .fold((0, 0.0_f64), |(at, best), (index, sample)| {
                if sample.abs() > best {
                    (index, sample.abs())
                } else {
                    (at, best)
                }
            });
    if peak <= 1e-9 {
        return Err(Refused::Silent);
    }
    // ⛔ An impulse response is loudest near its start, and decays.
    if peak_at > response.len() / 4 {
        return Err(Refused::NotAnImpulse);
    }
    let tail = &response[peak_at..];
    let quarter = tail.len() / 4;
    let first: f64 = tail[..quarter].iter().map(|s| s * s).sum();
    let last: f64 = tail[tail.len() - quarter..].iter().map(|s| s * s).sum();
    if quarter == 0 || last > first * 0.01 {
        return Err(Refused::NotAnImpulse);
    }
    // ⚠ Where it starts: the first sample within 40 dB of the peak.
    let onset = response
        .iter()
        .position(|sample| sample.abs() > peak * 0.01)
        .unwrap_or(0);
    let from_onset = &response[onset..];
    let broadband: Vec<f64> = from_onset.iter().map(|s| s * s).collect();
    let decay = rt60(&broadband, sample_rate).ok_or(Refused::NotAnImpulse)?;

    let mut band_decay = [decay; OCTAVES.len()];
    let mut band_level = [0.0_f64; OCTAVES.len()];
    for (index, hz) in OCTAVES.iter().enumerate() {
        if *hz >= sample_rate * 0.45 {
            continue;
        }
        let energy = band_energy(from_onset, *hz, sample_rate);
        let total: f64 = energy.iter().sum();
        let rt = rt60(&energy, sample_rate).unwrap_or(decay);
        band_decay[index] = rt;
        // ⚠ A band's energy is its starting level squared times how long it
        // rings: its level is the energy over its decay.
        band_level[index] = 10.0 * (total / rt.max(0.01)).max(1e-30).log10();
    }
    // ⛔ The decay is the middle's, 500 Hz and 1 kHz.
    let middle = f64::midpoint(band_decay[2], band_decay[3]).clamp(0.2, 100.0);
    let size = 2.0
        * 30.0_f64
            .powf((middle / 0.2).ln() / 50.0_f64.ln())
            .clamp(1.0, 30.0);
    #[allow(clippy::cast_precision_loss)]
    let predelay = (onset as f64 / sample_rate * 1_000.0).min(500.0);
    let mean_level = band_level.iter().sum::<f64>() / band_level.len() as f64;

    let mut settings = vec![
        ("mode", 0.0),
        ("era", 0.0),
        ("decay_mode", 0.0),
        ("decay", middle),
        ("size", size.clamp(2.0, 60.0)),
        ("predelay", predelay),
    ];
    // ⛔ The decay-rate EQ: a low shelf, three bells, a high shelf — each the
    // octave's decay against the middle's.
    let decay_bands: [(&str, &str, &str, &str, usize, f64, f64); 5] = [
        (
            "decay_eq1_shape",
            "decay_eq1_frequency",
            "decay_eq1_time",
            "decay_eq1_q",
            0,
            2.0,
            125.0,
        ),
        (
            "decay_eq2_shape",
            "decay_eq2_frequency",
            "decay_eq2_time",
            "decay_eq2_q",
            1,
            1.0,
            250.0,
        ),
        (
            "decay_eq3_shape",
            "decay_eq3_frequency",
            "decay_eq3_time",
            "decay_eq3_q",
            4,
            1.0,
            2_000.0,
        ),
        (
            "decay_eq4_shape",
            "decay_eq4_frequency",
            "decay_eq4_time",
            "decay_eq4_q",
            5,
            1.0,
            4_000.0,
        ),
        (
            "decay_eq5_shape",
            "decay_eq5_frequency",
            "decay_eq5_time",
            "decay_eq5_q",
            6,
            3.0,
            8_000.0,
        ),
    ];
    for (shape, freq, time, q, octave, kind, hz) in decay_bands {
        let ratio = (band_decay[octave] / middle).clamp(0.1, 4.0);
        let used = (ratio - 1.0).abs() > 0.05;
        settings.push((shape, if used { kind } else { 0.0 }));
        settings.push((freq, hz));
        settings.push((time, ratio));
        settings.push((q, 0.7));
    }
    // ⛔ The post EQ: each octave's starting level against the mean.
    let post_bands: [(&str, &str, &str, &str, usize, f64, f64); 5] = [
        (
            "band1_shape",
            "band1_frequency",
            "band1_gain",
            "band1_q",
            0,
            2.0,
            125.0,
        ),
        (
            "band2_shape",
            "band2_frequency",
            "band2_gain",
            "band2_q",
            1,
            1.0,
            250.0,
        ),
        (
            "band3_shape",
            "band3_frequency",
            "band3_gain",
            "band3_q",
            3,
            1.0,
            1_000.0,
        ),
        (
            "band4_shape",
            "band4_frequency",
            "band4_gain",
            "band4_q",
            5,
            1.0,
            4_000.0,
        ),
        (
            "band5_shape",
            "band5_frequency",
            "band5_gain",
            "band5_q",
            6,
            3.0,
            8_000.0,
        ),
    ];
    for (shape, freq, gain, q, octave, kind, hz) in post_bands {
        let lift = (band_level[octave] - mean_level).clamp(-12.0, 12.0);
        let used = lift.abs() > 0.5;
        settings.push((shape, if used { kind } else { 0.0 }));
        settings.push((freq, hz));
        settings.push((gain, lift));
        settings.push((q, 0.7));
    }
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// A response of our own making: `gap` seconds of silence, then seeded
    /// noise falling 60 dB in `rt60` seconds, its lows (under 120 Hz) falling
    /// in `low_rt60`.
    fn made(gap: f64, rt60: f64, low_rt60: f64) -> Vec<f64> {
        let mut noise = crate::rng::stream(3, "test/impulse");
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (silent, frames) = (
            (gap * RATE) as usize,
            ((gap + rt60.max(low_rt60) * 1.3) * RATE) as usize,
        );
        let mut low = Svf::new(Band::low_pass(120.0, 0.707), RATE);
        let mut high = Svf::new(Band::high_pass(120.0, 0.707), RATE);
        (0..frames)
            .map(|frame| {
                if frame < silent {
                    return 0.0;
                }
                #[allow(clippy::cast_precision_loss)]
                let t = (frame - silent) as f64 / RATE;
                let n = noise.bipolar();
                let lows = low.process(n) * 10.0_f64.powf(-3.0 * t / low_rt60);
                let highs = high.process(n) * 10.0_f64.powf(-3.0 * t / rt60);
                lows + highs
            })
            .collect()
    }

    fn value(settings: &[(&'static str, f64)], id: &str) -> f64 {
        settings
            .iter()
            .find(|(key, _)| *key == id)
            .map_or(f64::NAN, |(_, value)| *value)
    }

    #[test]
    fn a_response_of_our_own_is_read_into_its_decay_and_its_gap() {
        let settings = match_reverb(&made(0.03, 1.5, 3.0), RATE).expect("an impulse response");
        let decay = value(&settings, "decay");
        assert!(
            (decay - 1.5).abs() / 1.5 < 0.1,
            "a 1.5 s response read {decay:.3} s"
        );
        let predelay = value(&settings, "predelay");
        assert!(
            (predelay - 30.0).abs() < 2.0,
            "a 30 ms gap read {predelay:.1} ms"
        );
        // ⚠ The lows ring twice as long, and the low shelf says so.
        let low = value(&settings, "decay_eq1_time");
        assert!(low > 1.4, "the lows' decay read ×{low:.2}");
        assert!((value(&settings, "decay_eq1_shape") - 2.0).abs() < 1e-9);
    }

    #[test]
    fn a_sweep_and_a_reversed_file_are_refused() {
        // ⛔ A sine sweep of constant level: loud to its end, never decaying.
        let sweep: Vec<f64> = (0..96_000)
            .map(|frame| {
                #[allow(clippy::cast_precision_loss)]
                let t = frame as f64 / RATE;
                (core::f64::consts::TAU * (20.0 * t + 2_000.0 * t * t)).sin() * 0.5
            })
            .collect();
        assert_eq!(match_reverb(&sweep, RATE), Err(Refused::NotAnImpulse));
        let mut reversed = made(0.0, 1.0, 1.0);
        reversed.reverse();
        assert_eq!(match_reverb(&reversed, RATE), Err(Refused::NotAnImpulse));
        assert_eq!(match_reverb(&[0.0; 100], RATE), Err(Refused::TooShort));
        assert_eq!(match_reverb(&vec![0.0; 48_000], RATE), Err(Refused::Silent));
    }

    #[test]
    fn every_setting_names_a_control_the_reverb_has() {
        let spec = crate::registry::find("reverb").expect("on the roster");
        let settings = match_reverb(&made(0.01, 2.0, 2.0), RATE).expect("an impulse response");
        for (id, value) in settings {
            let index = spec
                .index_of(id)
                .unwrap_or_else(|| panic!("{id} is not a control"));
            let param = spec.params[index];
            assert!(
                (param.clamp(value) - value).abs() < 1e-9,
                "{id} = {value} is outside {}–{}",
                param.min,
                param.max
            );
        }
    }
}
