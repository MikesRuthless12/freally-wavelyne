//! ⛔⛔ **Audio imported to a table** (TASK-663) — pitch-detected slicing and FFT resynthesis,
//! and a producer's own tables of any frame size.
//!
//! ▶ The device decodes the file, detects its pitch with `wavelyne-studio`'s YIN (one pitch
//! detector, never a second) and hands both here: the samples as one channel, and the pitch as a
//! [`PitchTrack`]. Everything else — where each cycle starts, how it is resampled to [`FRAME`]
//! samples, how a frame is resynthesised — is these pure functions.
//!
//! | [`Method`] | each frame | pitch |
//! |---|---|---|
//! | [`Method::Cycles`] | one detected cycle, both ends on rising zero crossings | per cycle |
//! | [`Method::Average`] | one cycle at the file's median period, its start on a zero crossing | one |
//! | [`Method::Resynthesis`] | four detected cycles through the FFT, their harmonics kept and nothing between them | per cycle |
//! | [`Method::Spectral`] | a window's spectrum read as the frame's harmonics (the file split into the frames asked for) | none |
//! | [`Method::Size`] | the next `size` samples (2,048: the common layout; any other size resampled) | none |
//! | [`Method::SingleCycle`] | the whole file, as one cycle | none |
//!
//! ⚠ When a file holds more cycles than a table has frames, the frames are spread evenly through
//! it, so the table sweeps the whole sound.

use super::spectrum::{synthesise_harmonics, PARTIALS};
use super::{Frames, MAX_FRAMES};
use crate::table::build::{analyse, Fourier, Harmonics};
use crate::table::FRAME;

/// ⛔ The largest frame size a table file may have (resampled to [`FRAME`]).
pub const MAX_SIZE: usize = 1 << 16;

/// ⛔ The smallest.
pub const MIN_SIZE: usize = 16;

/// How many cycles one resynthesised frame is measured over.
const CYCLES: usize = 4;

/// Zero crossings of the resampler's kernel either side of its centre, at its cutoff.
const ZEROS: f64 = 16.0;

/// ⛔ A file's pitch over time: entry `i` is the pitch (Hz) heard around sample `i · hop`, or
/// `None` where nothing pitched was heard.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PitchTrack {
    /// Samples between entries.
    pub hop: usize,
    /// The pitch at each.
    pub hz: Vec<Option<f64>>,
}

impl PitchTrack {
    /// The pitch nearest `position` (samples) that was heard — the nearest entry with one.
    #[must_use]
    pub fn at(&self, position: f64) -> Option<f64> {
        let hop = self.hop.max(1) as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let centre =
            ((position / hop).round().max(0.0) as usize).min(self.hz.len().saturating_sub(1));
        let usable = |index: usize| {
            self.hz
                .get(index)
                .copied()
                .flatten()
                .filter(|hz| hz.is_finite() && *hz > 0.0)
        };
        (0..self.hz.len()).find_map(|reach| {
            usable(centre + reach).or_else(|| centre.checked_sub(reach).and_then(usable))
        })
    }

    /// The median of every pitch heard.
    #[must_use]
    pub fn median(&self) -> Option<f64> {
        let mut heard: Vec<f64> = self
            .hz
            .iter()
            .flatten()
            .copied()
            .filter(|hz| hz.is_finite() && *hz > 0.0)
            .collect();
        if heard.is_empty() {
            return None;
        }
        heard.sort_by(f64::total_cmp);
        Some(heard[heard.len() / 2])
    }
}

/// ⛔ How audio becomes frames. ⛔ Append only: a recipe stores the order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// One detected cycle a frame.
    Cycles,
    /// One cycle a frame at the median period.
    Average,
    /// Four detected cycles a frame, resynthesised from their harmonics.
    Resynthesis,
    /// A window's spectrum a frame.
    Spectral,
    /// A constant frame size.
    Size(usize),
    /// The whole file one cycle.
    SingleCycle,
}

impl Method {
    /// ⛔ Whether it needs the file's pitch.
    #[must_use]
    pub const fn needs_pitch(self) -> bool {
        matches!(self, Self::Cycles | Self::Average | Self::Resynthesis)
    }
}

/// ⛔ Why audio could not become a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// Not enough audio for one frame.
    TooShort,
    /// No pitch heard anywhere, for a method that needs one.
    NoPitch,
    /// A sample that is not a number.
    NotANumber,
    /// A frame size outside [`MIN_SIZE`] ..= [`MAX_SIZE`].
    BadSize,
}

impl ImportError {
    /// ⛔ A stable key for the face to say it in words (`wavetableEditor.import.<key>`).
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::TooShort => "tooShort",
            Self::NoPitch => "noPitch",
            Self::NotANumber => "notANumber",
            Self::BadSize => "badSize",
        }
    }
}

/// The Blackman window over `u` in `−1 ..= 1`.
fn blackman(u: f64) -> f64 {
    let pi = core::f64::consts::PI;
    0.42 + 0.5 * (pi * u).cos() + 0.08 * (2.0 * pi * u).cos()
}

/// ⛔⛔ **`length` samples of `source` from `start`, resampled to `out.len()`** — a windowed
/// sinc, its cutoff lowered when it reads faster than one source sample an output so nothing
/// folds back. Silence beyond either end of the source.
pub fn resample(source: &[f32], start: f64, length: f64, out: &mut [f64]) {
    let count = out.len().max(1) as f64;
    let step = length / count;
    let cutoff = 0.5 / step.max(1.0);
    let half = ZEROS / (2.0 * cutoff);
    #[allow(clippy::cast_possible_truncation)]
    let reach = half.ceil() as isize + 1;
    for (k, slot) in out.iter_mut().enumerate() {
        let position = start + k as f64 * step;
        #[allow(clippy::cast_possible_truncation)]
        let centre = position.floor() as isize;
        let mut sum = 0.0;
        for j in centre - reach..=centre + reach {
            let Ok(index) = usize::try_from(j) else {
                continue;
            };
            let Some(value) = source.get(index) else {
                continue;
            };
            let distance = position - j as f64;
            let u = distance / half;
            if u.abs() >= 1.0 {
                continue;
            }
            let x = 2.0 * cutoff * distance;
            let sinc = if x.abs() < 1e-12 {
                1.0
            } else {
                (core::f64::consts::PI * x).sin() / (core::f64::consts::PI * x)
            };
            sum += f64::from(*value) * 2.0 * cutoff * sinc * blackman(u);
        }
        *slot = sum;
    }
}

/// ⛔ **One cycle of any length as a frame of [`FRAME`] samples**, read round and round:
/// copied as it is at [`FRAME`]; through the FFT at any other power of two (exact: its
/// harmonics up to [`PARTIALS`]); resampled by [`resample`] otherwise.
pub fn fit(cycle: &[f32], fourier: &mut dyn Fourier) -> Vec<f64> {
    let len = cycle.len();
    if len == FRAME {
        return cycle.iter().map(|v| f64::from(*v)).collect();
    }
    if len >= 4 && len.is_power_of_two() {
        let samples: Vec<f64> = cycle.iter().map(|v| f64::from(*v)).collect();
        return synthesise_harmonics(&analyse(&samples, fourier), fourier);
    }
    if len == 0 {
        return vec![0.0; FRAME];
    }
    // ⚠ Read round: the cycle with a kernel's reach of itself either side.
    let reach = (ZEROS as usize) * (len / FRAME + 1) + 2;
    let mut round = Vec::with_capacity(len + 2 * reach);
    for k in 0..len + 2 * reach {
        round.push(cycle[(k + len * (reach / len + 1) - reach) % len]);
    }
    let mut out = vec![0.0; FRAME];
    resample(&round, reach as f64, len as f64, &mut out);
    out
}

/// The nearest rising zero crossing to `near` within `reach` samples, between samples.
fn rising_crossing(samples: &[f32], near: f64, reach: f64) -> Option<f64> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let low = ((near - reach).floor().max(1.0)) as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let high = ((near + reach).ceil().max(0.0) as usize).min(samples.len().saturating_sub(1));
    let mut best: Option<(f64, f64)> = None;
    for n in low..=high {
        let (a, b) = (f64::from(samples[n - 1]), f64::from(samples[n]));
        if a < 0.0 && b >= 0.0 {
            let at = (n - 1) as f64 + a / (a - b);
            let distance = (at - near).abs();
            if best.is_none_or(|(_, d)| distance < d) {
                best = Some((at, distance));
            }
        }
    }
    best.map(|(at, _)| at)
}

/// ⛔ **Every detected cycle**: where each starts and how long it is, both ends on rising zero
/// crossings where there are some near enough.
fn cycles(samples: &[f32], rate: f64, track: &PitchTrack) -> Result<Vec<(f64, f64)>, ImportError> {
    let len = samples.len() as f64;
    let first = track.at(0.0).ok_or(ImportError::NoPitch)?;
    let mut at = rising_crossing(samples, 0.0, rate / first).unwrap_or(0.0);
    let mut out = Vec::new();
    while let Some(hz) = track.at(at) {
        let period = rate / hz;
        if at + period >= len {
            break;
        }
        let mut next = rising_crossing(samples, at + period, 0.25 * period).unwrap_or(at + period);
        if next - at < 0.5 * period || next >= len {
            next = at + period;
        }
        out.push((at, next - at));
        at = next;
    }
    if out.is_empty() {
        return Err(ImportError::TooShort);
    }
    Ok(out)
}

/// `wanted` of `items` spread evenly from the first to the last (all of them when there are
/// no more than that).
fn spread<T: Copy>(items: &[T], wanted: usize) -> Vec<T> {
    let wanted = wanted.clamp(1, MAX_FRAMES);
    if items.len() <= wanted {
        return items.to_vec();
    }
    if wanted == 1 {
        return items.first().copied().into_iter().collect();
    }
    (0..wanted)
        .filter_map(|i| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let at = (i as f64 * (items.len() - 1) as f64 / (wanted - 1) as f64).round() as usize;
            items.get(at).copied()
        })
        .collect()
}

/// ⛔ A frame resynthesised from the harmonics of `count` cycles from `start`, each `length`.
fn resynthesised(
    samples: &[f32],
    start: f64,
    length: f64,
    count: usize,
    fourier: &mut dyn Fourier,
) -> Vec<f64> {
    let size = count * FRAME;
    let mut window = vec![0.0; size];
    resample(samples, start, length * count as f64, &mut window);
    let mut im = vec![0.0; size];
    fourier.forward(&mut window, &mut im);
    // ⚠ Exactly `count` cycles fill the window, so harmonic `h` is bin `count · h` and the bins
    // between hold what is not harmonic: left out.
    let scale = 2.0 / size as f64;
    let mut harmonics = Harmonics::default();
    for h in 1..=PARTIALS {
        let bin = count * h;
        if bin >= size / 2 {
            break;
        }
        harmonics.cos[h - 1] = window[bin] * scale;
        harmonics.sin[h - 1] = -im[bin] * scale;
    }
    synthesise_harmonics(&harmonics, fourier)
}

/// ⛔ A window of the file at `centre`, its spectrum as a frame's harmonics.
fn spectral_frame(samples: &[f32], centre: f64, fourier: &mut dyn Fourier) -> Vec<f64> {
    let mut re = vec![0.0; FRAME];
    let mut im = vec![0.0; FRAME];
    let mut weight = 0.0;
    #[allow(clippy::cast_possible_truncation)]
    let start = centre.round() as isize - (FRAME / 2) as isize;
    for (k, slot) in re.iter_mut().enumerate() {
        let w = 0.5 - 0.5 * (core::f64::consts::TAU * k as f64 / FRAME as f64).cos();
        weight += w;
        let value = usize::try_from(start + k as isize)
            .ok()
            .and_then(|at| samples.get(at))
            .map_or(0.0, |v| f64::from(*v));
        *slot = value * w;
    }
    fourier.forward(&mut re, &mut im);
    let scale = 2.0 / weight.max(1e-12);
    let mut harmonics = Harmonics::default();
    for h in 1..=PARTIALS {
        harmonics.cos[h - 1] = re[h] * scale;
        harmonics.sin[h - 1] = -im[h] * scale;
    }
    synthesise_harmonics(&harmonics, fourier)
}

/// ⛔ **A producer's own table file**: consecutive frames of `size` samples (any frame size
/// from [`MIN_SIZE`] to [`MAX_SIZE`]; a trailing part frame dropped), each fitted to [`FRAME`]
/// samples ([`fit`]: at 2,048, the bits as they are), at most [`MAX_FRAMES`].
///
/// # Errors
///
/// [`ImportError::BadSize`], [`ImportError::TooShort`] for less than a whole frame,
/// [`ImportError::NotANumber`].
pub fn layout(
    samples: &[f32],
    size: usize,
    fourier: &mut dyn Fourier,
) -> Result<Frames, ImportError> {
    import(
        samples,
        48_000.0,
        Method::Size(size),
        None,
        MAX_FRAMES,
        fourier,
    )
}

/// ⛔⛔ **Audio into a table** by `method`, at most `wanted` frames (1 to [`MAX_FRAMES`]).
/// `samples` is one channel at `rate`; `pitch` is its pitch track, for a method that needs one
/// ([`Method::needs_pitch`]).
///
/// # Errors
///
/// [`ImportError`]: no audio to speak of, no pitch heard, a sample that is not a number, a frame
/// size out of range.
pub fn import(
    samples: &[f32],
    rate: f64,
    method: Method,
    pitch: Option<&PitchTrack>,
    wanted: usize,
    fourier: &mut dyn Fourier,
) -> Result<Frames, ImportError> {
    if samples.iter().any(|v| !v.is_finite()) {
        return Err(ImportError::NotANumber);
    }
    if samples.len() < MIN_SIZE {
        return Err(ImportError::TooShort);
    }
    let rate = if rate.is_finite() && rate > 0.0 {
        rate
    } else {
        48_000.0
    };
    let wanted = wanted.clamp(1, MAX_FRAMES);
    let none = PitchTrack::default();
    let track = if method.needs_pitch() {
        pitch.ok_or(ImportError::NoPitch)?
    } else {
        &none
    };
    let made: Vec<Vec<f64>> = match method {
        Method::Size(size) => {
            if !(MIN_SIZE..=MAX_SIZE).contains(&size) {
                return Err(ImportError::BadSize);
            }
            let whole = (samples.len() / size).min(MAX_FRAMES).min(wanted);
            if whole == 0 {
                return Err(ImportError::TooShort);
            }
            (0..whole)
                .map(|frame| fit(&samples[frame * size..(frame + 1) * size], fourier))
                .collect()
        }
        Method::SingleCycle => vec![fit(samples, fourier)],
        Method::Spectral => {
            let count = wanted.min(samples.len() / MIN_SIZE).max(1);
            let region = samples.len() as f64 / count as f64;
            (0..count)
                .map(|i| spectral_frame(samples, (i as f64 + 0.5) * region, fourier))
                .collect()
        }
        Method::Cycles => spread(&cycles(samples, rate, track)?, wanted)
            .into_iter()
            .map(|(start, length)| {
                let mut out = vec![0.0; FRAME];
                resample(samples, start, length, &mut out);
                out
            })
            .collect(),
        Method::Average => {
            let hz = track.median().ok_or(ImportError::NoPitch)?;
            let period = rate / hz;
            let len = samples.len() as f64;
            let mut starts = Vec::new();
            let mut at = rising_crossing(samples, 0.0, period).unwrap_or(0.0);
            while at + period < len {
                starts.push(at);
                let next = at + period;
                at = rising_crossing(samples, next, 0.25 * period)
                    .filter(|found| *found > at + 0.5 * period)
                    .unwrap_or(next);
            }
            if starts.is_empty() {
                return Err(ImportError::TooShort);
            }
            spread(&starts, wanted)
                .into_iter()
                .map(|start| {
                    let mut out = vec![0.0; FRAME];
                    resample(samples, start, period, &mut out);
                    out
                })
                .collect()
        }
        Method::Resynthesis => {
            let len = samples.len() as f64;
            spread(&cycles(samples, rate, track)?, wanted)
                .into_iter()
                .map(|(start, length)| {
                    // ⚠ Four cycles where the file has them; fewer near its end.
                    let count = [CYCLES, 2, 1]
                        .into_iter()
                        .find(|count| start + length * *count as f64 <= len)
                        .unwrap_or(1);
                    resynthesised(samples, start, length, count, fourier)
                })
                .collect()
        }
    };
    Frames::from_frames(&made).map_err(|_| ImportError::TooShort)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::edit::spectrum::analyse as bins_of;
    use crate::testing::TestFourier;

    const RATE: f64 = 48_000.0;

    /// `seconds` of a tone at `hz`: harmonics 1 and 3 (a third as loud), the third shifted.
    fn tone(hz: impl Fn(f64) -> f64, samples: usize) -> Vec<f32> {
        let mut phase = 0.0;
        (0..samples)
            .map(|n| {
                let t = n as f64 / RATE;
                phase += hz(t) / RATE;
                let tau = core::f64::consts::TAU;
                #[allow(clippy::cast_possible_truncation)]
                let value =
                    (0.6 * (tau * phase).sin() + 0.2 * (3.0 * tau * phase + 0.5).sin()) as f32;
                value
            })
            .collect()
    }

    fn steady(hz: f64) -> PitchTrack {
        PitchTrack {
            hop: 256,
            hz: vec![Some(hz); 400],
        }
    }

    /// The harmonics a frame should have: 0.6 at 1, 0.2 at 3, nothing else.
    fn holds_the_tone(frames: &Frames, index: usize, tolerance: f64) {
        let bins = bins_of(frames.frame(index).expect("a frame"), &mut TestFourier);
        assert!(
            (bins.magnitude[0] - 0.6).abs() < tolerance,
            "h1 {}",
            bins.magnitude[0]
        );
        assert!(
            (bins.magnitude[2] - 0.2).abs() < tolerance,
            "h3 {}",
            bins.magnitude[2]
        );
        assert!(bins.magnitude[1] < tolerance, "h2 {}", bins.magnitude[1]);
        assert!(bins.magnitude[4] < tolerance, "h5 {}", bins.magnitude[4]);
    }

    #[test]
    fn a_resampled_cycle_keeps_its_shape_at_any_length() {
        // One cycle of a sine at a fractional length, read from a longer tone.
        for period in [37.3, 109.0, 480.0, 3_001.7] {
            let hz = RATE / period;
            let source = tone(|_| hz, 40_000);
            let mut out = vec![0.0; FRAME];
            let start = 5.0 * period;
            resample(&source, start, period, &mut out);
            let frames = Frames::from_frames(&[out]).expect("one");
            holds_the_tone(&frames, 0, 0.01);
        }
    }

    #[test]
    fn pitch_detected_cycles_become_frames_of_the_tone() {
        let source = tone(|_| 220.0, 48_000);
        let frames = import(
            &source,
            RATE,
            Method::Cycles,
            Some(&steady(220.0)),
            32,
            &mut TestFourier,
        )
        .expect("a pitched tone");
        assert_eq!(frames.count(), 32);
        for index in [0, 15, 31] {
            holds_the_tone(&frames, index, 0.01);
            // Each starts on its rising zero crossing: the frame's own phase is the tone's.
            let first = frames.frame(index).expect("a frame")[0];
            assert!(first.abs() < 0.02, "{first}");
        }
    }

    #[test]
    fn a_gliding_tone_is_followed_cycle_by_cycle() {
        // 110 Hz rising to 330 Hz over the file; the track says so. Every frame is still one
        // cycle: its energy in the fundamental, not smeared over two.
        let glide = |t: f64| 110.0 * 3.0_f64.powf(t);
        let source = tone(glide, 48_000);
        let track = PitchTrack {
            hop: 256,
            hz: (0..188)
                .map(|i| Some(glide(i as f64 * 256.0 / RATE)))
                .collect(),
        };
        let frames = import(
            &source,
            RATE,
            Method::Cycles,
            Some(&track),
            64,
            &mut TestFourier,
        )
        .expect("pitched");
        for index in [0, 32, 63] {
            holds_the_tone(&frames, index, 0.03);
        }
    }

    #[test]
    fn resynthesis_keeps_the_harmonics_and_leaves_the_noise_out() {
        // The tone under noise: the resynthesised frames hold the harmonics, cleaner than a cut
        // cycle does.
        let mut source = tone(|_| 200.0, 48_000);
        let mut random = crate::noise::Random::new(5);
        for value in &mut source {
            #[allow(clippy::cast_possible_truncation)]
            let noise = (0.05 * random.bipolar()) as f32;
            *value += noise;
        }
        let track = steady(200.0);
        let resynthesised = import(
            &source,
            RATE,
            Method::Resynthesis,
            Some(&track),
            8,
            &mut TestFourier,
        )
        .expect("pitched");
        let cut = import(
            &source,
            RATE,
            Method::Cycles,
            Some(&track),
            8,
            &mut TestFourier,
        )
        .expect("pitched");
        let residue = |frames: &Frames| -> f64 {
            (0..frames.count())
                .map(|index| {
                    let bins = bins_of(frames.frame(index).expect("a frame"), &mut TestFourier);
                    bins.magnitude
                        .iter()
                        .enumerate()
                        .filter(|(h, _)| *h != 0 && *h != 2)
                        .map(|(_, m)| m * m)
                        .sum::<f64>()
                })
                .sum()
        };
        for index in 0..8 {
            holds_the_tone(&resynthesised, index, 0.02);
        }
        assert!(residue(&resynthesised) < 0.5 * residue(&cut));
    }

    #[test]
    fn an_average_pitch_cuts_even_cycles() {
        let source = tone(|_| 300.0, 24_000);
        let frames = import(
            &source,
            RATE,
            Method::Average,
            Some(&steady(300.0)),
            256,
            &mut TestFourier,
        )
        .expect("pitched");
        assert!(frames.count() > 100);
        holds_the_tone(&frames, frames.count() / 2, 0.01);
    }

    #[test]
    fn a_table_file_of_any_frame_size_comes_in_whole() {
        // Frames of 4,096, 1,024 and 1,500 samples: each a cycle of the tone.
        for size in [4_096, 1_024, 1_500, FRAME] {
            let samples: Vec<f32> = (0..size * 3)
                .map(|n| {
                    let theta = (n % size) as f64 / size as f64;
                    let tau = core::f64::consts::TAU;
                    #[allow(clippy::cast_possible_truncation)]
                    let value =
                        (0.6 * (tau * theta).sin() + 0.2 * (3.0 * tau * theta + 0.5).sin()) as f32;
                    value
                })
                .collect();
            let frames = layout(&samples, size, &mut TestFourier).expect("whole frames");
            assert_eq!(frames.count(), 3, "{size}");
            // Exact through the FFT at a power of two; within the resampler's ripple otherwise.
            let tolerance = if size.is_power_of_two() { 1e-5 } else { 1e-3 };
            holds_the_tone(&frames, 1, tolerance);
        }
        // ⛔ The common layout comes in to the bit.
        let samples: Vec<f32> = (0..FRAME * 2)
            .map(|n| ((n * 7919) % 2001) as f32 / 1000.0 - 1.0)
            .collect();
        let frames = layout(&samples, FRAME, &mut TestFourier).expect("whole frames");
        assert_eq!(frames.samples(), samples.as_slice());
        assert_eq!(
            layout(&samples, 3, &mut TestFourier),
            Err(ImportError::BadSize)
        );
        assert_eq!(
            layout(&samples, MAX_SIZE * 2, &mut TestFourier),
            Err(ImportError::BadSize)
        );
        assert_eq!(
            layout(&samples[..1000], FRAME, &mut TestFourier),
            Err(ImportError::TooShort)
        );
    }

    #[test]
    fn a_single_cycle_and_a_spectral_split() {
        let cycle: Vec<f32> = (0..600)
            .map(|n| {
                #[allow(clippy::cast_possible_truncation)]
                let value = (0.6 * (core::f64::consts::TAU * n as f64 / 600.0).sin()
                    + 0.2 * (3.0 * core::f64::consts::TAU * n as f64 / 600.0 + 0.5).sin())
                    as f32;
                value
            })
            .collect();
        let frames =
            import(&cycle, RATE, Method::SingleCycle, None, 1, &mut TestFourier).expect("a cycle");
        assert_eq!(frames.count(), 1);
        holds_the_tone(&frames, 0, 1e-3);
        // A spectral split of a 1 kHz tone: each frame's strongest harmonic is the tone's bin.
        let source: Vec<f32> = (0..48_000)
            .map(|n| {
                #[allow(clippy::cast_possible_truncation)]
                let value =
                    (0.5 * (core::f64::consts::TAU * 1_000.0 * n as f64 / RATE).sin()) as f32;
                value
            })
            .collect();
        let frames =
            import(&source, RATE, Method::Spectral, None, 16, &mut TestFourier).expect("audio");
        assert_eq!(frames.count(), 16);
        let bins = bins_of(frames.frame(8).expect("a frame"), &mut TestFourier);
        let strongest = bins
            .magnitude
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(h, _)| h + 1);
        let expected = (1_000.0 * FRAME as f64 / RATE).round() as usize;
        assert!(
            strongest.abs_diff(expected) <= 1,
            "{strongest} for {expected}"
        );
    }

    #[test]
    fn audio_it_cannot_use_is_refused() {
        let source = tone(|_| 220.0, 4_800);
        assert_eq!(
            import(&source, RATE, Method::Cycles, None, 8, &mut TestFourier),
            Err(ImportError::NoPitch)
        );
        let silent = PitchTrack {
            hop: 256,
            hz: vec![None; 20],
        };
        assert_eq!(
            import(
                &source,
                RATE,
                Method::Cycles,
                Some(&silent),
                8,
                &mut TestFourier
            ),
            Err(ImportError::NoPitch)
        );
        assert_eq!(
            import(
                &source,
                RATE,
                Method::Average,
                Some(&silent),
                8,
                &mut TestFourier
            ),
            Err(ImportError::NoPitch)
        );
        assert_eq!(
            import(
                &source[..4],
                RATE,
                Method::SingleCycle,
                None,
                1,
                &mut TestFourier
            ),
            Err(ImportError::TooShort)
        );
        let mut broken = source;
        broken[3] = f32::NAN;
        assert_eq!(
            import(
                &broken,
                RATE,
                Method::SingleCycle,
                None,
                1,
                &mut TestFourier
            ),
            Err(ImportError::NotANumber)
        );
    }
}
