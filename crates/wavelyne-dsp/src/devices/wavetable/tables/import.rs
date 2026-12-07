//! ⛔ **Audio into a table, from the device side** (TASK-663): what only this crate can hand the
//! engine's import — a decoded file ([`SampleData`]) and its pitch, by `wavelyne-studio`'s YIN
//! (the one pitch detector, never a second).
//!
//! Off the audio thread, all of it: a producer's file is decoded by the app, brought here, and the
//! table that comes out is exported and loaded into the oscillator's slot like any table file.

use wavelyne_studio::yin::Yin;
use wavelyne_wavetable::table::edit::import::{self, ImportError, Method, PitchTrack};
use wavelyne_wavetable::table::edit::wav;
use wavelyne_wavetable::table::edit::Frames;
use wavelyne_wavetable::table::FRAME;

use super::Fft;
use crate::sample::SampleData;

/// ⛔ The lowest pitch a table is cut from: the piano's lowest A.
pub const LOWEST_HZ: f32 = 27.5;

/// ⛔ The highest: well above any voice, under a cycle of a few samples.
pub const HIGHEST_HZ: f32 = 4_000.0;

/// The fewest samples between two pitch readings.
const HOP: usize = 256;

/// ⛔ The most readings a track takes: a long file is read more sparsely, so the work is bounded
/// (an unpitched window costs YIN every lag it looks at).
pub const MAX_READINGS: usize = 1_000;

/// ⛔ **The fastest rate a pitch is tracked at** (TASK-676.2's review). YIN's first dip costs about
/// 1.5·P² a reading, P the longest period in samples, and an unpitched window never dips: at a
/// file's own 192 kHz an import took over a minute. [`HIGHEST_HZ`] is far under this rate's half.
pub const TRACK_RATE: f64 = 48_000.0;

/// ⛔ A file's two channels as one: their average where it has two, its one where it has one.
#[must_use]
pub fn mono(sample: &SampleData) -> Vec<f32> {
    let (left, right) = (sample.lane(0), sample.lane(1));
    if right.len() == left.len() {
        left.iter().zip(right).map(|(l, r)| 0.5 * (l + r)).collect()
    } else {
        left.to_vec()
    }
}

/// ⛔⛔ **A channel's pitch over time**, by YIN over [`LOWEST_HZ`] to [`HIGHEST_HZ`]: a reading
/// of the window centred every [`HOP`] samples — or sparser, so a long file takes at most
/// [`MAX_READINGS`].
#[must_use]
pub fn pitch_track(samples: &[f32], rate: f64) -> PitchTrack {
    // ⛔ A file faster than [`TRACK_RATE`] is tracked on a copy decimated by a whole factor (the
    // mean of each `factor` samples: a box whose first null is the new rate, far above any pitch
    // read), its hop given back in the file's own samples, so every reading sits where it did.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let factor = if rate.is_finite() && rate > TRACK_RATE {
        (rate / TRACK_RATE).ceil() as usize
    } else {
        1
    };
    if factor > 1 {
        #[allow(clippy::cast_precision_loss)]
        let decimated: Vec<f32> = samples
            .chunks(factor)
            .map(|chunk| chunk.iter().sum::<f32>() / chunk.len() as f32)
            .collect();
        #[allow(clippy::cast_precision_loss)]
        let track = pitch_track(&decimated, rate / factor as f64);
        return PitchTrack {
            hop: track.hop * factor,
            hz: track.hz,
        };
    }
    #[allow(clippy::cast_possible_truncation)]
    let rate_f32 = rate as f32;
    // ⚠ Exactly two and a half of the longest period, not the next power of two: YIN's work on
    // a window grows with its length times the longest lag.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let window = ((rate_f32 / LOWEST_HZ * 2.5).ceil() as usize).max(64);
    let mut yin = Yin::with_range(rate_f32, window, LOWEST_HZ, HIGHEST_HZ);
    let window = yin.window();
    let hop = HOP.max(samples.len().div_ceil(MAX_READINGS));
    let mut padded = vec![0.0_f32; samples.len() + window];
    padded[window / 2..window / 2 + samples.len()].copy_from_slice(samples);
    let hz = (0..samples.len().div_ceil(hop))
        .map(|i| {
            padded
                .get(i * hop..i * hop + window)
                .and_then(|frame| yin.detect(frame))
                .map(|(hz, _)| f64::from(hz))
        })
        .collect();
    PitchTrack { hop, hz }
}

/// ⛔⛔ **A file into a table** by `method`, its channels as one, at most `wanted` frames.
///
/// # Errors
///
/// [`ImportError`].
pub fn from_sample(
    sample: &SampleData,
    method: Method,
    wanted: usize,
) -> Result<Frames, ImportError> {
    from_channel(&mono(sample), sample.source_rate(), method, wanted)
}

/// One channel into a table.
fn from_channel(
    samples: &[f32],
    rate: f64,
    method: Method,
    wanted: usize,
) -> Result<Frames, ImportError> {
    let track = method.needs_pitch().then(|| pitch_track(samples, rate));
    import::import(
        samples,
        rate,
        method,
        track.as_ref(),
        wanted,
        &mut Fft::default(),
    )
}

/// ⛔ **A stereo file split across two oscillators**: its left channel's table and its right's,
/// each cut by `method` on its own pitch.
///
/// # Errors
///
/// [`ImportError`], the left channel's first.
pub fn from_stereo(
    sample: &SampleData,
    method: Method,
    wanted: usize,
) -> Result<(Frames, Frames), ImportError> {
    let rate = sample.source_rate();
    Ok((
        from_channel(sample.lane(0), rate, method, wanted)?,
        from_channel(sample.lane(1), rate, method, wanted)?,
    ))
}

/// ⛔⛔ **A producer's own table file**: `bytes` is the file as it is on disk (read only for its
/// frame-size marker, [`wav::frame_size`]) and `sample` the same file decoded by the app. Frames
/// of any size come in resampled to [`FRAME`]; a file without a marker is taken as the common
/// layout, and one shorter than a frame as a single cycle.
///
/// # Errors
///
/// [`ImportError`].
pub fn from_table_file(bytes: &[u8], sample: &SampleData) -> Result<Frames, ImportError> {
    let channel = mono(sample);
    let size = wav::frame_size(bytes).unwrap_or(FRAME);
    let mut fft = Fft::default();
    if channel.len() < size {
        return import::import(
            &channel,
            sample.source_rate(),
            Method::SingleCycle,
            None,
            1,
            &mut fft,
        );
    }
    import::layout(&channel, size, &mut fft)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_wavetable::table::edit::spectrum::analyse;

    const RATE: f64 = 44_100.0;

    fn tone(hz: f64, seconds: f64) -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = (seconds * RATE) as usize;
        (0..count)
            .map(|n| {
                let phase = core::f64::consts::TAU * hz * n as f64 / RATE;
                #[allow(clippy::cast_possible_truncation)]
                let value = (0.5 * phase.sin() + 0.25 * (2.0 * phase).sin()) as f32;
                value
            })
            .collect()
    }

    #[test]
    fn yin_hears_the_pitch_a_table_is_cut_at() {
        for hz in [41.2, 110.0, 523.25, 1_760.0] {
            let track = pitch_track(&tone(hz, 0.5), RATE);
            let heard = track.median().expect("a pitch");
            assert!((heard - hz).abs() < hz * 0.01, "{heard} for {hz}");
        }
        // Silence has none.
        assert!(pitch_track(&vec![0.0; 22_050], RATE).median().is_none());
        // A long file is read more sparsely, and still heard.
        let long = pitch_track(&tone(98.0, 30.0), RATE);
        assert!(long.hz.len() <= MAX_READINGS, "{}", long.hz.len());
        assert!((long.median().expect("a pitch") - 98.0).abs() < 1.0);
    }

    /// ⛔ TASK-676.2: YIN ran at the file's own rate, so a 192 kHz recording with no pitch to find
    /// cost every lag of every reading — a minute or more for two seconds of noise.
    #[test]
    fn a_high_rate_file_is_tracked_at_a_bounded_cost() {
        let rate = 192_000.0;
        let mut random = wavelyne_wavetable::noise::Random::new(11);
        #[allow(clippy::cast_possible_truncation)]
        let noise: Vec<f32> = (0..384_000)
            .map(|_| (0.5 * random.bipolar()) as f32)
            .collect();
        let started = std::time::Instant::now();
        let track = pitch_track(&noise, rate);
        let took = started.elapsed();
        assert!(
            took < std::time::Duration::from_secs(10),
            "two seconds of noise at 192 kHz took {took:?}"
        );
        assert!(
            track.hop.is_multiple_of(4),
            "the hop in the file's own samples: {}",
            track.hop
        );
        // And a pitch at that rate is still heard, where it is.
        #[allow(clippy::cast_possible_truncation)]
        let note: Vec<f32> = (0..96_000)
            .map(|n| {
                let phase = core::f64::consts::TAU * 110.0 * f64::from(n) / rate;
                (0.5 * phase.sin() + 0.25 * (2.0 * phase).sin()) as f32
            })
            .collect();
        let heard = pitch_track(&note, rate).median().expect("a pitch");
        assert!((heard - 110.0).abs() < 1.1, "{heard}");
    }

    #[test]
    fn a_recorded_note_becomes_a_table_of_its_cycles() {
        let lane = tone(196.0, 1.0);
        let sample = SampleData::from_lanes(lane.clone(), lane, RATE);
        for method in [Method::Cycles, Method::Average, Method::Resynthesis] {
            let frames = from_sample(&sample, method, 64).expect("a pitched note");
            assert_eq!(frames.count(), 64, "{method:?}");
            let bins = analyse(frames.frame(32).expect("a frame"), &mut Fft::default());
            assert!(
                (bins.magnitude[0] - 0.5).abs() < 0.02,
                "{method:?}: {}",
                bins.magnitude[0]
            );
            assert!(
                (bins.magnitude[1] - 0.25).abs() < 0.02,
                "{method:?}: {}",
                bins.magnitude[1]
            );
            assert!(
                bins.magnitude[2] < 0.02,
                "{method:?}: {}",
                bins.magnitude[2]
            );
        }
        // A breath has no pitch to cut at.
        let mut random = wavelyne_wavetable::noise::Random::new(7);
        let noise: Vec<f32> = (0..22_050)
            .map(|_| {
                #[allow(clippy::cast_possible_truncation)]
                let x = (0.5 * random.bipolar()) as f32;
                x
            })
            .collect();
        let breath = SampleData::from_lanes(noise.clone(), noise, RATE);
        assert_eq!(
            from_sample(&breath, Method::Cycles, 16),
            Err(ImportError::NoPitch)
        );
    }

    #[test]
    fn a_stereo_file_splits_into_two_tables() {
        let sample = SampleData::from_lanes(tone(110.0, 0.5), tone(220.0, 0.5), RATE);
        let (left, right) = from_stereo(&sample, Method::Cycles, 8).expect("both pitched");
        let mut fft = Fft::default();
        // Each is its own channel's cycle: the same shape at its own pitch.
        for frames in [&left, &right] {
            let bins = analyse(frames.frame(4).expect("a frame"), &mut fft);
            assert!((bins.magnitude[0] - 0.5).abs() < 0.02);
        }
    }

    #[test]
    fn a_table_file_of_another_frame_size_comes_in_by_its_marker() {
        // Frames of 1,024 samples, the marker saying so.
        let size = 1_024;
        let lane: Vec<f32> = (0..size * 4)
            .map(|n| {
                let theta = (n % size) as f64 / size as f64;
                #[allow(clippy::cast_possible_truncation)]
                let value = (0.8 * (core::f64::consts::TAU * theta).sin()) as f32;
                value
            })
            .collect();
        let mut bytes = b"RIFF\0\0\0\0WAVE".to_vec();
        bytes.extend_from_slice(b"clm ");
        bytes.extend_from_slice(&7_u32.to_le_bytes());
        bytes.extend_from_slice(b"<!>1024\0");
        let sample = SampleData::from_lanes(lane.clone(), lane.clone(), 48_000.0);
        let frames = from_table_file(&bytes, &sample).expect("whole frames");
        assert_eq!(frames.count(), 4);
        let bins = analyse(frames.frame(2).expect("a frame"), &mut Fft::default());
        assert!((bins.magnitude[0] - 0.8).abs() < 1e-5);
        // With no marker it is the common layout: two frames of 2,048.
        let frames = from_table_file(b"", &sample).expect("whole frames");
        assert_eq!(frames.count(), 2);
        // Shorter than a frame: one cycle.
        let short = SampleData::from_lanes(lane[..size].to_vec(), lane[..size].to_vec(), 48_000.0);
        let frames = from_table_file(b"", &short).expect("a cycle");
        assert_eq!(frames.count(), 1);
        let bins = analyse(frames.frame(0).expect("a frame"), &mut Fft::default());
        assert!((bins.magnitude[0] - 0.8).abs() < 1e-5);
    }
}
